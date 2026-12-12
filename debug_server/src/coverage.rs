use std::{
	cell::RefCell,
	collections::{BTreeMap, HashMap}
};

use auxtools::{
	internals::{
		instruction_hook,
		raw_types::{
			procs::{ExecutionContext, ProcId},
			strings::StringId
		},
		runtime_tables
	},
	*
};
use auxtools_protocol::{Coverage, CoveredFile, CoveredLine, HELPER_FILE};

use crate::{code_index::Code, instruction_hooking::original_code};

pub const DBG_LINE: u32 = dmasm::Opcode::DbgLine.word();
const DBG_FILE: u32 = dmasm::Opcode::DbgFile.word();

const MOST_LINES: usize = 1 << 22;

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const BRANCH_OPCODES: [u32; 14] = [
	dmasm::Opcode::Jnz.word(),
	dmasm::Opcode::Jz.word(),
	dmasm::Opcode::Switch.word(),
	dmasm::Opcode::PickSwitch.word(),
	dmasm::Opcode::SwitchRange.word(),
	dmasm::Opcode::PickProb.word(),
	dmasm::Opcode::JmpOr.word(),
	dmasm::Opcode::JmpAnd.word(),
	dmasm::Opcode::JnzLoop.word(),
	dmasm::Opcode::JzLoop.word(),
	dmasm::Opcode::ForRange.word(),
	dmasm::Opcode::ForRangeStep.word(),
	dmasm::Opcode::SetCacheJmpIfNull.word(),
	dmasm::Opcode::SetCachePopJmpIfNull.word()
];

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BranchKind {
	Binary,
	Multiway
}

#[cfg_attr(not(test), allow(dead_code))]
const fn branch_kind(opcode: dmasm::Opcode) -> Option<BranchKind> {
	match opcode {
		dmasm::Opcode::Jnz
		| dmasm::Opcode::Jz
		| dmasm::Opcode::JmpOr
		| dmasm::Opcode::JmpAnd
		| dmasm::Opcode::JnzLoop
		| dmasm::Opcode::JzLoop
		| dmasm::Opcode::ForRange
		| dmasm::Opcode::ForRangeStep
		| dmasm::Opcode::SetCacheJmpIfNull
		| dmasm::Opcode::SetCachePopJmpIfNull => Some(BranchKind::Binary),
		dmasm::Opcode::Switch | dmasm::Opcode::PickSwitch | dmasm::Opcode::SwitchRange | dmasm::Opcode::PickProb => Some(BranchKind::Multiway),
		_ => None
	}
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Debug, PartialEq, Eq)]
struct BranchSite {
	offset: u32,
	opcode: dmasm::Opcode,
	file: String,
	line: u32,
	decision: u32,
	targets: Vec<u32>
}

#[cfg_attr(not(test), allow(dead_code))]
fn discover_branches(words: &[u32], has_caller_and_callee: bool, mut file_name: impl FnMut(u32) -> Option<String>) -> Vec<BranchSite> {
	let Ok(scanned) = dmasm::scan_for(words, has_caller_and_callee) else {
		return vec![];
	};
	let starts: Vec<u32> = scanned.instructions.iter().map(|ins| ins.offset).collect();
	let is_start = |offset: u32| starts.binary_search(&offset).is_ok();

	let mut files: Vec<String> = vec![];
	let mut file_ids: HashMap<u32, Option<usize>> = HashMap::new();
	let mut decisions: HashMap<(usize, u32), u32> = HashMap::new();
	let mut current_file: Option<usize> = None;
	let mut current_line: Option<u32> = None;
	let mut label_at = 0;
	let mut sites = vec![];

	for ins in &scanned.instructions {
		let start = ins.offset;
		let end = start + ins.bytecode.len() as u32;
		while label_at < scanned.label_operands.len() && scanned.label_operands[label_at].word_offset < start {
			label_at += 1;
		}
		let labels_start = label_at;
		while label_at < scanned.label_operands.len() && scanned.label_operands[label_at].word_offset < end {
			label_at += 1;
		}
		let labels = &scanned.label_operands[labels_start..label_at];

		match ins.opcode {
			dmasm::Opcode::DbgFile => {
				current_file = ins.bytecode.get(1).copied().and_then(|id| {
					*file_ids.entry(id).or_insert_with(|| {
						let name = file_name(id)?;
						if let Some(existing) = files.iter().position(|file| *file == name) {
							Some(existing)
						} else {
							files.push(name);
							Some(files.len() - 1)
						}
					})
				});
				current_line = None;
				continue;
			}
			dmasm::Opcode::DbgLine => {
				current_line = ins.bytecode.get(1).copied();
				continue;
			}
			_ => {}
		}

		let Some(kind) = branch_kind(ins.opcode) else {
			continue;
		};
		let (Some(file_idx), Some(line)) = (current_file, current_line) else {
			continue;
		};
		if line == 0 || line as usize >= MOST_LINES || files[file_idx] == HELPER_FILE {
			continue;
		}

		let mut targets = Vec::new();
		let mut add_target = |dest: u32| {
			if is_start(dest) && !targets.contains(&dest) {
				targets.push(dest);
			}
		};
		match kind {
			BranchKind::Binary => {
				add_target(end);
				if let Some(label) = labels.first() {
					add_target(label.target);
				}
			}
			BranchKind::Multiway => {
				for label in labels {
					add_target(label.target);
				}
			}
		}

		if targets.len() < 2 {
			continue;
		}

		let decision = decisions.entry((file_idx, line)).or_insert(0);
		let ordinal = *decision;
		*decision += 1;
		sites.push(BranchSite {
			offset: start,
			opcode: ins.opcode,
			file: files[file_idx].clone(),
			line,
			decision: ordinal,
			targets
		});
	}

	sites
}

struct File {
	name: String,
	hits: Vec<u32>
}

struct Recording {
	files: HashMap<u32, Box<File>>,
	last: (u32, *mut File)
}

static RECORDING: ByondCell<RefCell<Option<Box<Recording>>>> = ByondCell::new(|| RefCell::new(None));

fn take(byond: Byond) -> Option<Box<Recording>> {
	RECORDING.get(byond).ok()?.try_borrow_mut().ok()?.take()
}

pub fn start(byond: Byond) {
	if let Some(mut recording) = RECORDING.get(byond).ok().and_then(|recording| recording.try_borrow_mut().ok()) {
		*recording = Some(Box::new(Recording {
			files: HashMap::new(),
			last: (0, std::ptr::null_mut())
		}));
	}
	instruction_hook::hear_all();
}

pub fn running(byond: Byond) -> bool {
	RECORDING
		.get(byond)
		.is_ok_and(|recording| recording.try_borrow().is_ok_and(|recording| recording.is_some()))
}

pub fn stop(byond: Byond) -> Option<Coverage> {
	let recording = take(byond)?;
	instruction_hook::hear_all();
	Some(recording.report(byond))
}

pub fn discard(byond: Byond) {
	if take(byond).is_some() {
		instruction_hook::hear_all();
	}
}

#[shutdown(world)]
fn coverage_shutdown(byond: Byond) {
	discard(byond);
}

#[inline]
pub fn enter(byond: Byond, ctx: *mut ExecutionContext) {
	let Some(mut recording) = RECORDING.get(byond).ok().and_then(|recording| recording.try_borrow_mut().ok()) else {
		return;
	};
	unsafe {
		let Some(recording) = recording.as_mut() else {
			return;
		};
		let at = (*(*ctx).bytecode()).add(*(*ctx).bytecode_offset() as usize);
		if *at == DBG_LINE && !matches!(*at.add(2), DBG_LINE | DBG_FILE) {
			recording.ran(*(*ctx).filename(), *at.add(1));
		}
	}
}

impl Recording {
	#[inline]
	unsafe fn ran(&mut self, file: StringId, line: u32) {
		if self.last.0 != file.index() || self.last.1.is_null() {
			let known = self.files.entry(file.index()).or_insert_with(|| {
				let name = unsafe { StringRef::from_id(file) };
				Box::new(File {
					name: String::from_utf8_lossy(&name.to_bytes()).into_owned(),
					hits: vec![]
				})
			});
			self.last = (file.index(), &mut **known);
		}
		let hits = unsafe { &mut (*self.last.1).hits };
		let line = line as usize;
		if line >= hits.len() {
			if line >= MOST_LINES {
				return;
			}
			hits.resize(line + 1, 0);
		}
		hits[line] = hits[line].saturating_add(1);
	}

	fn report(self, byond: Byond) -> Coverage {
		let mut files = lines_with_code(byond);
		for file in self.files.into_values() {
			let Some(lines) = files.get_mut(&file.name) else {
				continue;
			};
			for (line, hits) in lines.iter_mut() {
				*hits += file.hits.get(*line as usize).copied().unwrap_or(0) as u64;
			}
		}
		Coverage {
			files: files
				.into_iter()
				.map(|(file, lines)| CoveredFile {
					file,
					lines: lines.into_iter().map(|(line, hits)| CoveredLine { line, hits }).collect()
				})
				.collect()
		}
	}
}

fn lines_with_code(byond: Byond) -> BTreeMap<String, BTreeMap<u32, u64>> {
	let mut files: BTreeMap<String, BTreeMap<u32, u64>> = BTreeMap::new();
	for id in 0..unsafe { runtime_tables::proc_count() } {
		let Some(proc) = auxtools::internals::procs::from_id(byond, ProcId::new(id)) else {
			continue;
		};
		let code = Code::read(&original_code(&proc), &mut crate::DisassembleEnv { byond });
		for (file, line) in code.lines_with_code() {
			if file == HELPER_FILE {
				continue;
			}
			match files.get_mut(file) {
				Some(lines) => {
					lines.entry(line).or_insert(0);
				}
				None => {
					files.insert(file.to_owned(), BTreeMap::from([(line, 0)]));
				}
			}
		}
	}
	files
}

#[cfg(test)]
mod tests {
	use dmasm::Opcode;

	use super::*;

	fn file(id: u32) -> [u32; 2] {
		[Opcode::DbgFile.word(), id]
	}

	fn line(number: u32) -> [u32; 2] {
		[Opcode::DbgLine.word(), number]
	}

	fn test_file_name(id: u32) -> Option<String> {
		match id {
			0 => Some(HELPER_FILE.to_owned()),
			99 => None,
			other => Some(format!("file{}.dm", other))
		}
	}

	#[test]
	fn branch_opcode_table_matches_branch_kind() {
		let mut found = vec![];
		for word in 0..0x200u32 {
			if let Some(opcode) = Opcode::from_word(word) {
				if branch_kind(opcode).is_some() {
					found.push(word);
				}
			}
		}
		assert_eq!(found, BRANCH_OPCODES);
		for excluded in [
			Opcode::Jmp,
			Opcode::JmpLoop,
			Opcode::Catch,
			Opcode::TryJmp,
			Opcode::Try,
			Opcode::Throw,
			Opcode::Spawn,
			Opcode::IterNext,
			Opcode::KeyValueIter,
			Opcode::Test,
			Opcode::Pick,
			Opcode::Ret,
			Opcode::End,
			Opcode::Sleep,
			Opcode::CallGlob
		] {
			assert_eq!(branch_kind(excluded), None, "{:?} must be excluded", excluded);
		}
	}

	#[test]
	fn discovers_all_binary_opcodes_including_backward_and_variable_length_ranges() {
		const LOCAL: u32 = 0xFFDA;
		const SET_CACHE: u32 = 0xFFDC;
		const SRC: u32 = 0xFFCE;

		let mut words: Vec<u32> = vec![];
		words.extend(file(1));
		words.extend(line(10));
		let loop_head = words.len() as u32;
		words.extend([Opcode::PushInt.word(), 1]);

		let jnz_at = words.len() as u32;
		words.extend([Opcode::Jnz.word(), 0]);
		let jz_at = words.len() as u32;
		words.extend([Opcode::Jz.word(), 0]);
		let jmp_or_at = words.len() as u32;
		words.extend([Opcode::JmpOr.word(), 0]);
		let jmp_and_at = words.len() as u32;
		words.extend([Opcode::JmpAnd.word(), 0]);
		let jnz_loop_at = words.len() as u32;
		words.extend([Opcode::JnzLoop.word(), loop_head]);
		let jz_loop_at = words.len() as u32;
		words.extend([Opcode::JzLoop.word(), loop_head]);
		let for_range_at = words.len() as u32;
		words.extend([Opcode::ForRange.word(), 0, LOCAL, 0]);
		let for_range_step_at = words.len() as u32;
		words.extend([Opcode::ForRangeStep.word(), 0, SET_CACHE, SRC, 7]);
		let cache_jmp_at = words.len() as u32;
		words.extend([Opcode::SetCacheJmpIfNull.word(), 0]);
		let cache_pop_at = words.len() as u32;
		words.extend([Opcode::SetCachePopJmpIfNull.word(), 0]);
		let done = words.len() as u32;
		words.push(Opcode::Ret.word());

		for at in [
			jnz_at,
			jz_at,
			jmp_or_at,
			jmp_and_at,
			for_range_at,
			for_range_step_at,
			cache_jmp_at,
			cache_pop_at
		] {
			words[at as usize + 1] = done;
		}

		let sites = discover_branches(&words, true, test_file_name);
		let summary: Vec<_> = sites
			.iter()
			.map(|site| (site.offset, site.opcode, site.line, site.decision, site.targets.clone()))
			.collect();
		assert_eq!(
			summary,
			[
				(jnz_at, Opcode::Jnz, 10, 0, vec![jz_at, done]),
				(jz_at, Opcode::Jz, 10, 1, vec![jmp_or_at, done]),
				(jmp_or_at, Opcode::JmpOr, 10, 2, vec![jmp_and_at, done]),
				(jmp_and_at, Opcode::JmpAnd, 10, 3, vec![jnz_loop_at, done]),
				(jnz_loop_at, Opcode::JnzLoop, 10, 4, vec![jz_loop_at, loop_head]),
				(jz_loop_at, Opcode::JzLoop, 10, 5, vec![for_range_at, loop_head]),
				(for_range_at, Opcode::ForRange, 10, 6, vec![for_range_step_at, done]),
				(for_range_step_at, Opcode::ForRangeStep, 10, 7, vec![cache_jmp_at, done]),
				(cache_jmp_at, Opcode::SetCacheJmpIfNull, 10, 8, vec![cache_pop_at, done]),
				(cache_pop_at, Opcode::SetCachePopJmpIfNull, 10, 9, vec![done])
			][..9]
		);
		assert_eq!(sites.len(), 9);
		assert!(sites.iter().all(|site| site.file == "file1.dm"));

		let mut separate = words;
		let after_pop = done;
		separate[cache_pop_at as usize + 1] = loop_head;
		let sites = discover_branches(&separate, true, test_file_name);
		assert_eq!(sites.len(), 10);
		assert_eq!(sites[9], BranchSite {
			offset: cache_pop_at,
			opcode: Opcode::SetCachePopJmpIfNull,
			file: "file1.dm".to_owned(),
			line: 10,
			decision: 9,
			targets: vec![after_pop, loop_head]
		});
	}

	#[test]
	fn discovers_multiway_opcodes_preserving_table_order_and_deduplicating() {
		let mut words: Vec<u32> = vec![];
		words.extend(file(1));
		words.extend(line(20));
		let switch_at = words.len() as u32;
		words.extend([Opcode::Switch.word(), 3, 0, 0, 0, 0, 0, 0, 0x2A, 0x3F80, 0, 0, 0]);
		words.extend(line(21));
		let pick_switch_at = words.len() as u32;
		words.extend([Opcode::PickSwitch.word(), 2, 10, 0, 30, 0, 0]);
		words.extend(line(22));
		let switch_range_at = words.len() as u32;
		words.extend([Opcode::SwitchRange.word(), 1, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0]);
		words.extend(line(23));
		let pick_prob_at = words.len() as u32;
		words.extend([Opcode::PickProb.word(), 3, 0, 0, 0]);

		let a = words.len() as u32;
		words.push(Opcode::Pop.word());
		let b = words.len() as u32;
		words.push(Opcode::Pop.word());
		let c = words.len() as u32;
		words.push(Opcode::Pop.word());
		let default = words.len() as u32;
		words.push(Opcode::Ret.word());

		words[switch_at as usize + 4] = b;
		words[switch_at as usize + 7] = a;
		words[switch_at as usize + 11] = b;
		words[switch_at as usize + 12] = default;

		words[pick_switch_at as usize + 3] = a;
		words[pick_switch_at as usize + 5] = default;
		words[pick_switch_at as usize + 6] = default;

		words[switch_range_at as usize + 6] = c;
		words[switch_range_at as usize + 10] = a;
		words[switch_range_at as usize + 13] = c;
		words[switch_range_at as usize + 14] = default;

		words[pick_prob_at as usize + 2] = c;
		words[pick_prob_at as usize + 3] = a;
		words[pick_prob_at as usize + 4] = c;

		let sites = discover_branches(&words, true, test_file_name);
		assert_eq!(sites, [
			BranchSite {
				offset: switch_at,
				opcode: Opcode::Switch,
				file: "file1.dm".to_owned(),
				line: 20,
				decision: 0,
				targets: vec![b, a, default]
			},
			BranchSite {
				offset: pick_switch_at,
				opcode: Opcode::PickSwitch,
				file: "file1.dm".to_owned(),
				line: 21,
				decision: 0,
				targets: vec![a, default]
			},
			BranchSite {
				offset: switch_range_at,
				opcode: Opcode::SwitchRange,
				file: "file1.dm".to_owned(),
				line: 22,
				decision: 0,
				targets: vec![c, a, default]
			},
			BranchSite {
				offset: pick_prob_at,
				opcode: Opcode::PickProb,
				file: "file1.dm".to_owned(),
				line: 23,
				decision: 0,
				targets: vec![c, a]
			}
		]);
	}

	#[test]
	fn skips_excluded_opcodes_invalid_targets_and_filtered_locations() {
		let mut words: Vec<u32> = vec![];
		words.extend([Opcode::Jz.word(), 6]);
		words.extend(file(0));
		words.extend(line(5));
		words.extend([Opcode::Jz.word(), 12]);
		words.extend(file(1));
		words.extend([Opcode::Jz.word(), 12]);
		words.extend(line(0));
		words.extend([Opcode::Jz.word(), 14]);
		words.extend(line(MOST_LINES as u32));
		words.extend([Opcode::Jz.word(), 18]);
		words.extend(line(10));
		words.extend([Opcode::Jmp.word(), 22]);
		words.extend([Opcode::Spawn.word(), 24]);
		words.extend([Opcode::Try.word(), 26]);
		let mid_instruction_jz = words.len() as u32;
		words.extend([Opcode::Jz.word(), 1]);
		let oob_jz = words.len() as u32;
		words.extend([Opcode::Jz.word(), 999]);
		let same_target_switch = words.len() as u32;
		words.extend([Opcode::Switch.word(), 1, 0, 0, 0, 0]);
		let kept_jz = words.len() as u32;
		words.extend([Opcode::Jz.word(), 0]);
		words.extend(file(2));
		let unlined_file2_jz = words.len() as u32;
		words.extend([Opcode::Jz.word(), 0]);
		words.extend(line(3));
		let file2_jz = words.len() as u32;
		words.extend([Opcode::Jz.word(), 0]);
		words.extend(file(99));
		words.extend(line(4));
		let unknown_file_jz = words.len() as u32;
		words.extend([Opcode::Jz.word(), 0]);
		words.extend(file(1));
		words.extend(line(10));
		let returned_to_file1_jz = words.len() as u32;
		words.extend([Opcode::Jz.word(), 0]);
		let end = words.len() as u32;
		words.push(Opcode::Ret.word());

		words[same_target_switch as usize + 4] = end;
		words[same_target_switch as usize + 5] = end;
		words[kept_jz as usize + 1] = end;
		words[unlined_file2_jz as usize + 1] = end;
		words[file2_jz as usize + 1] = end;
		words[unknown_file_jz as usize + 1] = end;
		words[returned_to_file1_jz as usize + 1] = end;

		let sites = discover_branches(&words, true, test_file_name);
		assert_eq!(
			sites,
			[
				BranchSite {
					offset: kept_jz,
					opcode: Opcode::Jz,
					file: "file1.dm".to_owned(),
					line: 10,
					decision: 0,
					targets: vec![kept_jz + 2, end]
				},
				BranchSite {
					offset: file2_jz,
					opcode: Opcode::Jz,
					file: "file2.dm".to_owned(),
					line: 3,
					decision: 0,
					targets: vec![file2_jz + 2, end]
				},
				BranchSite {
					offset: returned_to_file1_jz,
					opcode: Opcode::Jz,
					file: "file1.dm".to_owned(),
					line: 10,
					decision: 1,
					targets: vec![end]
				}
			][..2]
		);
		let _ = (mid_instruction_jz, oob_jz);

		let mut with_distinct_return = words;
		with_distinct_return[returned_to_file1_jz as usize + 1] = kept_jz;
		let sites = discover_branches(&with_distinct_return, true, test_file_name);
		assert_eq!(sites.len(), 3);
		assert_eq!(sites[2].file, "file1.dm");
		assert_eq!(sites[2].line, 10);
		assert_eq!(sites[2].decision, 1);
		assert_eq!(sites[2].targets, vec![end, kept_jz]);
	}

	#[test]
	fn respects_byond_version_for_caller_operand_length() {
		const CALLER: u32 = 0xFFF0;

		let mut words: Vec<u32> = vec![];
		words.extend(file(1));
		words.extend(line(7));
		let range_at = words.len() as u32;
		words.extend([Opcode::ForRange.word(), 0, CALLER]);
		let after = words.len() as u32;
		words.push(Opcode::Pop.word());
		let exit = words.len() as u32;
		words.push(Opcode::Ret.word());
		words[range_at as usize + 1] = exit;

		let sites_516 = discover_branches(&words, true, test_file_name);
		let sites_515 = discover_branches(&words, false, test_file_name);
		assert_eq!(sites_516.len(), 1);
		assert_eq!(sites_515.len(), 1);
		assert_eq!(sites_516[0].targets, vec![after, exit]);
		assert_eq!(sites_515[0].targets, vec![after, exit]);

		let trailing = [file(1).as_slice(), line(7).as_slice(), &[Opcode::Jz.word(), 0]].concat();
		assert_eq!(discover_branches(&trailing, true, test_file_name), []);
	}
}
