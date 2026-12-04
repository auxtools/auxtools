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
