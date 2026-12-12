use std::{
	collections::{HashMap, HashSet},
	sync::OnceLock
};

use byond_scan::Module;

use crate::registry::{self, builds, Platform};

const LEFT: usize = 0x0;
const RIGHT: usize = 0x4;
const PARENT: usize = 0x8;
const LARGER: usize = 0xC;
const SMALLER: usize = 0x10;
const ID: usize = 0x14;
const COLOR: usize = 0x18;
const ICON: usize = 0x30;
const OVERLAYS: usize = 0x38;
const UNDERLAYS: usize = 0x3C;
const UNUSED_ID: usize = 0xFFFF;
const RED: u16 = 0;
const BLACK: u16 = 1;
const FREE: u16 = 0xFFFF;
const MAX_TREE_DEPTH: usize = 128;

const TREE: usize = 0x14;
const TABLE: usize = 0x40;
const CAPACITY: usize = 0x44;

const POINTERS_515: usize = 0x70;
const POINTERS_516: usize = 0x74;
const RESOURCE_TAG: u8 = 0x0C;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointerField {
	pub tag: usize,
	pub data: usize
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppearanceLayout {
	pub left: usize,
	pub right: usize,
	pub parent: usize,
	pub larger: usize,
	pub smaller: usize,
	pub id: usize,
	pub color: usize,
	pub icon: usize,
	pub overlays: usize,
	pub underlays: usize,
	pub pointers: [PointerField; 3],
	pub manager_tree: usize,
	pub manager_table: usize,
	pub manager_capacity: usize
}

impl AppearanceLayout {
	const fn expected(build: u32) -> Self {
		let base = if build >= builds::FIRST_516 { POINTERS_516 } else { POINTERS_515 };
		Self {
			left: LEFT,
			right: RIGHT,
			parent: PARENT,
			larger: LARGER,
			smaller: SMALLER,
			id: ID,
			color: COLOR,
			icon: ICON,
			overlays: OVERLAYS,
			underlays: UNDERLAYS,
			pointers: [
				PointerField { tag: base, data: base + 4 },
				PointerField {
					tag: base + 8,
					data: base + 12
				},
				PointerField {
					tag: base + 16,
					data: base + 20
				}
			],
			manager_tree: TREE,
			manager_table: TABLE,
			manager_capacity: CAPACITY
		}
	}

	pub fn validate(&self, build: u32) -> Result<(), String> {
		let manager_fields = [
			("manager tree", self.manager_tree, 12usize, 4usize),
			("manager table", self.manager_table, 4, 4),
			("manager capacity", self.manager_capacity, 4, 4)
		];
		check_field_ranges(&manager_fields)?;

		let node_fields = [
			("left link", self.left, 4usize, 4usize),
			("right link", self.right, 4, 4),
			("parent link", self.parent, 4, 4),
			("larger link", self.larger, 4, 4),
			("smaller link", self.smaller, 4, 4),
			("node ID", self.id, 4, 4),
			("node color", self.color, 2, 2),
			("icon", self.icon, 4, 4),
			("overlays", self.overlays, 4, 4),
			("underlays", self.underlays, 4, 4),
			("mouse pointer 0 tag", self.pointers[0].tag, 4, 4),
			("mouse pointer 0 data", self.pointers[0].data, 4, 4),
			("mouse pointer 1 tag", self.pointers[1].tag, 4, 4),
			("mouse pointer 1 data", self.pointers[1].data, 4, 4),
			("mouse pointer 2 tag", self.pointers[2].tag, 4, 4),
			("mouse pointer 2 data", self.pointers[2].data, 4, 4)
		];
		check_field_ranges(&node_fields)?;

		for (index, pointer) in self.pointers.iter().enumerate() {
			if pointer.tag.checked_add(4) != Some(pointer.data) {
				return Err(format!(
					"mouse pointer {index} data offset 0x{:X} does not follow tag offset 0x{:X} by 4 bytes",
					pointer.data, pointer.tag
				));
			}
		}
		for index in 0..2 {
			let current = self.pointers[index].tag;
			let next = self.pointers[index + 1].tag;
			if current.checked_add(8) != Some(next) {
				return Err(format!(
					"mouse pointer {} at 0x{:X} does not follow pointer {index} at 0x{:X} by 8 bytes",
					index + 1,
					next,
					current
				));
			}
		}

		let expected = Self::expected(build);
		let checks = [
			("manager tree", self.manager_tree, expected.manager_tree),
			("manager table", self.manager_table, expected.manager_table),
			("manager capacity", self.manager_capacity, expected.manager_capacity),
			("left link", self.left, expected.left),
			("right link", self.right, expected.right),
			("parent link", self.parent, expected.parent),
			("larger link", self.larger, expected.larger),
			("smaller link", self.smaller, expected.smaller),
			("node ID", self.id, expected.id),
			("node color", self.color, expected.color),
			("icon", self.icon, expected.icon),
			("overlays", self.overlays, expected.overlays),
			("underlays", self.underlays, expected.underlays),
			("mouse pointers", self.pointers[0].tag, expected.pointers[0].tag)
		];
		for (name, actual, want) in checks {
			if actual != want {
				return Err(format!("appearance {name} offset is 0x{actual:X}, expected 0x{want:X}"));
			}
		}
		Ok(())
	}
}

fn check_field_ranges(fields: &[(&str, usize, usize, usize)]) -> Result<(), String> {
	for &(name, offset, width, align) in fields {
		if offset % align != 0 {
			return Err(format!("appearance {name} offset 0x{offset:X} is not {align}-byte aligned"));
		}
		if offset.checked_add(width).is_none() {
			return Err(format!("appearance {name} offset 0x{offset:X} overflows"));
		}
	}
	for (i, &(name_a, start_a, width_a, _)) in fields.iter().enumerate() {
		let end_a = start_a + width_a;
		for &(name_b, start_b, width_b, _) in &fields[i + 1..] {
			let end_b = start_b + width_b;
			if start_a < end_b && start_b < end_a {
				return Err(format!(
					"appearance {name_a} (0x{start_a:X}..0x{end_a:X}) overlaps {name_b} (0x{start_b:X}..0x{end_b:X})"
				));
			}
		}
	}
	Ok(())
}

fn resolve_executable(module: &Module, platform: Platform, version: (u32, u32), name: &str) -> Result<usize, String> {
	let found = registry::resolve_traced(module, platform, version, name)?;
	if !module.is_executable(found.extraction_address) {
		return Err(format!(
			"{name} recipe at 0x{:X} is not in an executable section",
			found.extraction_address
		));
	}
	Ok(found.value)
}

fn resolve_layout_offsets(module: &Module, platform: Platform, version: (u32, u32)) -> Result<AppearanceLayout, String> {
	let get = |name| resolve_executable(module, platform, version, name);
	Ok(AppearanceLayout {
		left: get("appearance_node_left")?,
		right: get("appearance_node_right")?,
		parent: get("appearance_node_parent")?,
		larger: get("appearance_node_larger")?,
		smaller: get("appearance_node_smaller")?,
		id: get("appearance_node_id")?,
		color: get("appearance_node_color")?,
		icon: get("appearance_icon")?,
		overlays: get("appearance_overlays")?,
		underlays: get("appearance_underlays")?,
		pointers: [
			PointerField {
				tag: get("appearance_pointer_0_tag")?,
				data: get("appearance_pointer_0_data")?
			},
			PointerField {
				tag: get("appearance_pointer_1_tag")?,
				data: get("appearance_pointer_1_data")?
			},
			PointerField {
				tag: get("appearance_pointer_2_tag")?,
				data: get("appearance_pointer_2_data")?
			}
		],
		manager_tree: get("appearance_manager_tree")?,
		manager_table: get("appearance_manager_table")?,
		manager_capacity: get("appearance_manager_capacity")?
	})
}

struct ResolvedAppearance {
	manager_global: usize,
	connection_count: usize,
	connections: usize,
	send: usize,
	compare: usize,
	unlink: usize,
	rebalance: usize,
	bounds: usize,
	layout: AppearanceLayout
}

fn validate_symbols(module: &Module, resolved: &ResolvedAppearance, build: u32) -> Result<(), String> {
	resolved.layout.validate(build)?;
	let functions = [
		("appearance_send", resolved.send),
		("appearance_compare", resolved.compare),
		("appearance_tree_unlink", resolved.unlink),
		("appearance_tree_rebalance", resolved.rebalance),
		("appearance_update_bounds", resolved.bounds)
	];
	for (name, addr) in functions {
		if addr == 0 {
			return Err(format!("{name} resolved to a null address"));
		}
		if !module.is_executable(addr) {
			return Err(format!("{name} at 0x{addr:X} is not in an executable section"));
		}
	}
	if resolved.unlink == resolved.rebalance {
		return Err("could not distinguish appearance-tree unlink and rebalance functions".to_owned());
	}
	let globals = [
		("appearance_manager", resolved.manager_global),
		("connection_count", resolved.connection_count),
		("connections", resolved.connections)
	];
	for (name, addr) in globals {
		if addr == 0 {
			return Err(format!("{name} resolved to a null address"));
		}
		if addr % 4 != 0 {
			return Err(format!("{name} at 0x{addr:X} is not 4-byte aligned"));
		}
		let end = addr
			.checked_add(4)
			.ok_or_else(|| format!("{name} at 0x{addr:X} overflows the address space"))?;
		if !(addr..end).all(|byte| module.is_writable(byte)) {
			return Err(format!("{name} at 0x{addr:X}..0x{end:X} is not within a writable section"));
		}
	}
	for (i, &(name_a, start_a)) in globals.iter().enumerate() {
		let end_a = start_a + 4;
		for &(name_b, start_b) in &globals[i + 1..] {
			let end_b = start_b + 4;
			if start_a < end_b && start_b < end_a {
				return Err(format!(
					"{name_a} (0x{start_a:X}..0x{end_a:X}) overlaps {name_b} (0x{start_b:X}..0x{end_b:X})"
				));
			}
		}
	}
	Ok(())
}

fn resolve_and_validate(module: &Module, platform: Platform, version: (u32, u32)) -> Result<ResolvedAppearance, String> {
	let get = |name| resolve_executable(module, platform, version, name);
	let resolved = ResolvedAppearance {
		manager_global: get("appearance_manager")?,
		connection_count: get("connection_count")?,
		connections: get("connections")?,
		send: get("appearance_send")?,
		compare: get("appearance_compare")?,
		unlink: get("appearance_tree_unlink")?,
		rebalance: get("appearance_tree_rebalance")?,
		bounds: get("appearance_update_bounds")?,
		layout: resolve_layout_offsets(module, platform, version)?
	};
	validate_symbols(module, &resolved, version.1)?;
	Ok(resolved)
}

pub fn check_module(module: &Module, platform: Platform, version: (u32, u32)) -> Result<AppearanceLayout, String> {
	Ok(resolve_and_validate(module, platform, version)?.layout)
}

#[cfg(windows)]
type Compare = extern "thiscall" fn(*const u8, *const u8) -> i32;
#[cfg(windows)]
type TreeFn = extern "thiscall" fn(*mut u8, *mut u8) -> *mut u8;
#[cfg(windows)]
type Bounds = extern "thiscall" fn(*mut u8);
#[cfg(unix)]
type Compare = extern "C" fn(*const u8, *const u8) -> i32;
#[cfg(unix)]
type TreeFn = extern "C" fn(*mut u8, *mut u8) -> *mut u8;
#[cfg(unix)]
type Bounds = extern "C" fn(*mut u8);

struct Tables {
	manager_global: usize,
	connection_count: usize,
	connections: usize,
	send: usize,
	compare: Compare,
	unlink: TreeFn,
	rebalance: TreeFn,
	bounds: Bounds,
	layout: AppearanceLayout
}

static TABLES: OnceLock<Result<Tables, String>> = OnceLock::new();

fn find() -> Result<Tables, String> {
	let (module, version) = registry::current_module_and_version()?;
	let resolved = resolve_and_validate(&module, Platform::RUNNING, version)?;
	let tables = unsafe {
		Tables {
			manager_global: resolved.manager_global,
			connection_count: resolved.connection_count,
			connections: resolved.connections,
			send: resolved.send,
			compare: std::mem::transmute::<usize, Compare>(resolved.compare),
			unlink: std::mem::transmute::<usize, TreeFn>(resolved.unlink),
			rebalance: std::mem::transmute::<usize, TreeFn>(resolved.rebalance),
			bounds: std::mem::transmute::<usize, Bounds>(resolved.bounds),
			layout: resolved.layout
		}
	};
	Ok(tables)
}

fn tables() -> Result<&'static Tables, String> {
	TABLES
		.get_or_init(find)
		.as_ref()
		.map_err(|e| format!("resource reload unavailable on this BYOND build: {e}"))
}

pub unsafe fn check() -> Result<(), String> {
	let tables = tables()?;
	unsafe { Appearances::new(tables)?.check().map_err(unexpected) }
}

fn unexpected(why: String) -> String {
	format!("BYOND's appearance tree is not laid out as expected ({why}), so the resource reload made no changes")
}

const unsafe fn word(at: *mut u8, offset: usize) -> *mut *mut u8 {
	at.add(offset) as *mut *mut u8
}
unsafe fn link(node: *mut u8, offset: usize) -> *mut u8 {
	*word(node, offset)
}
unsafe fn set_link(node: *mut u8, offset: usize, to: *mut u8) {
	*word(node, offset) = to;
}
const unsafe fn color_at(node: *mut u8, offset: usize) -> u16 {
	if node.is_null() {
		BLACK
	} else {
		*(node.add(offset) as *const u16)
	}
}
unsafe fn set_color_at(node: *mut u8, offset: usize, color: u16) {
	*(node.add(offset) as *mut u16) = color;
}

struct Appearances<'a> {
	tables: &'a Tables,
	tree: *mut *mut u8,
	table: *mut *mut u8,
	capacity: usize
}

impl<'a> Appearances<'a> {
	unsafe fn new(tables: &'a Tables) -> Result<Self, String> {
		let manager = *(tables.manager_global as *const *mut u8);
		if manager.is_null() {
			return Err("the appearance manager is not initialized yet".to_owned());
		}
		let layout = tables.layout;
		let tree = manager.add(layout.manager_tree) as *mut *mut u8;
		let table = *(manager.add(layout.manager_table) as *const *mut *mut u8);
		let capacity = *(manager.add(layout.manager_capacity) as *const u32) as usize;
		if table.is_null() && (capacity > 0 || !(*tree).is_null()) {
			return Err("the appearance table is not initialized yet".to_owned());
		}
		Ok(Appearances {
			tables,
			tree,
			table,
			capacity
		})
	}

	const fn layout(&self) -> AppearanceLayout {
		self.tables.layout
	}

	const unsafe fn color(&self, node: *mut u8) -> u16 {
		color_at(node, self.layout().color)
	}

	unsafe fn set_color(&self, node: *mut u8, color: u16) {
		set_color_at(node, self.layout().color, color);
	}

	const unsafe fn node_id(&self, node: *mut u8) -> u32 {
		*(node.add(self.layout().id) as *const u32)
	}

	unsafe fn live(&self) -> impl Iterator<Item = *mut u8> + '_ {
		(0..self.capacity).filter_map(move |id| {
			let node = *self.table.add(id);
			(!node.is_null() && self.color(node) != FREE).then_some(node)
		})
	}

	unsafe fn root(&self) -> *mut u8 {
		*self.tree
	}

	unsafe fn check(&self) -> Result<(), String> {
		let layout = self.layout();
		let live = self.live().count();
		let bad = |why: &str| Err(why.to_owned());
		let root = self.root();
		if !root.is_null() && !link(root, layout.parent).is_null() {
			return bad("the root has a parent");
		}
		if self.color(root) != BLACK {
			return bad("the root is not black");
		}
		let mut black_height = None;
		let mut count = 0usize;
		let mut skipped_id = 0usize;
		let mut previous: *mut u8 = std::ptr::null_mut();
		let mut node = root;
		let mut steps = 0usize;
		while !node.is_null() && !link(node, layout.left).is_null() {
			steps += 1;
			if steps >= MAX_TREE_DEPTH {
				return bad("the tree exceeds the maximum red-black depth");
			}
			node = link(node, layout.left);
		}
		if node != *self.tree.add(1) {
			return bad("the smallest node does not match the header");
		}
		while !node.is_null() {
			count += 1;
			if count > live + 1 {
				return bad("the tree has more nodes than appearances");
			}
			if link(node, layout.smaller) != previous {
				return bad("the threaded list does not follow the tree");
			}
			let node_color = self.color(node);
			if node_color != RED && node_color != BLACK {
				return bad("a node is neither red nor black");
			}
			let mut leaf = false;
			for child in [layout.left, layout.right] {
				let child = link(node, child);
				leaf |= child.is_null();
				if !child.is_null() && link(child, layout.parent) != node {
					return bad("a child does not point to its parent");
				}
				if node_color == RED && self.color(child) == RED {
					return bad("a red node has a red child");
				}
			}
			if leaf {
				let (mut blacks, mut depth, mut at) = (0, 0, node);
				while !at.is_null() && depth < MAX_TREE_DEPTH {
					blacks += usize::from(self.color(at) == BLACK);
					depth += 1;
					at = link(at, layout.parent);
				}
				if *black_height.get_or_insert(blacks) != blacks || depth == MAX_TREE_DEPTH {
					return bad("the tree is not balanced as a red-black tree");
				}
			}
			if !previous.is_null() && self.compare(previous, node) > 0 {
				return bad("the nodes are not in comparator order");
			}
			let id = self.node_id(node) as usize;
			let listed = id < self.capacity && *self.table.add(id) == node;
			if !listed {
				let unlisted = id == UNUSED_ID && (id >= self.capacity || (*self.table.add(id)).is_null());
				if !unlisted || skipped_id > 0 {
					return bad("a node's ID does not map back to it");
				}
				skipped_id += 1;
			}
			previous = node;
			if !link(node, layout.right).is_null() {
				node = link(node, layout.right);
				let mut steps = 0usize;
				while !link(node, layout.left).is_null() {
					steps += 1;
					if steps >= MAX_TREE_DEPTH {
						return bad("the tree exceeds the maximum red-black depth");
					}
					node = link(node, layout.left);
				}
			} else {
				let mut child = node;
				node = link(node, layout.parent);
				let mut steps = 0usize;
				while !node.is_null() && link(node, layout.right) == child {
					steps += 1;
					if steps >= MAX_TREE_DEPTH {
						return bad("the tree exceeds the maximum red-black depth");
					}
					child = node;
					node = link(node, layout.parent);
				}
			}
			if link(previous, layout.larger) != node {
				return bad("the threaded list does not follow the tree");
			}
		}
		if previous != *self.tree.add(2) {
			return bad("the largest node does not match the header");
		}
		if count - skipped_id != live {
			return bad("some appearances are not in the tree");
		}
		Ok(())
	}

	unsafe fn compare(&self, a: *mut u8, b: *mut u8) -> i32 {
		(self.tables.compare)(a, b)
	}

	unsafe fn rotate(&self, x: *mut u8, left: bool) {
		let layout = self.layout();
		let (toward, away) = if left {
			(layout.left, layout.right)
		} else {
			(layout.right, layout.left)
		};
		let y = link(x, away);
		set_link(x, away, link(y, toward));
		if !link(y, toward).is_null() {
			set_link(link(y, toward), layout.parent, x);
		}
		let parent = link(x, layout.parent);
		set_link(y, layout.parent, parent);
		if parent.is_null() {
			*self.tree = y;
		} else if link(parent, layout.left) == x {
			set_link(parent, layout.left, y);
		} else {
			set_link(parent, layout.right, y);
		}
		set_link(y, toward, x);
		set_link(x, layout.parent, y);
	}

	unsafe fn insert(&self, node: *mut u8) {
		let layout = self.layout();
		set_link(node, layout.left, std::ptr::null_mut());
		set_link(node, layout.right, std::ptr::null_mut());
		self.set_color(node, RED);
		let root = self.root();
		if root.is_null() {
			set_link(node, layout.parent, std::ptr::null_mut());
			set_link(node, layout.larger, std::ptr::null_mut());
			set_link(node, layout.smaller, std::ptr::null_mut());
			*self.tree = node;
			*self.tree.add(1) = node;
			*self.tree.add(2) = node;
			self.set_color(node, BLACK);
			return;
		}
		let mut parent = root;
		let mut order;
		loop {
			order = self.compare(node, parent);
			let child = link(parent, if order > 0 { layout.right } else { layout.left });
			if child.is_null() {
				break;
			}
			parent = child;
		}
		set_link(node, layout.parent, parent);
		if order > 0 {
			set_link(parent, layout.right, node);
			let mut at = parent;
			while !link(at, layout.larger).is_null() && self.compare(node, link(at, layout.larger)) > 0 {
				at = link(at, layout.larger);
			}
			let larger = link(at, layout.larger);
			set_link(node, layout.smaller, at);
			set_link(node, layout.larger, larger);
			if larger.is_null() {
				*self.tree.add(2) = node;
			} else {
				set_link(larger, layout.smaller, node);
			}
			set_link(at, layout.larger, node);
		} else {
			set_link(parent, layout.left, node);
			let mut at = parent;
			while !link(at, layout.smaller).is_null() && self.compare(link(at, layout.smaller), node) > 0 {
				at = link(at, layout.smaller);
			}
			let smaller = link(at, layout.smaller);
			set_link(node, layout.larger, at);
			set_link(node, layout.smaller, smaller);
			if smaller.is_null() {
				*self.tree.add(1) = node;
			} else {
				set_link(smaller, layout.larger, node);
			}
			set_link(at, layout.smaller, node);
		}

		let mut z = node;
		while self.color(link(z, layout.parent)) == RED {
			let parent = link(z, layout.parent);
			let grand = link(parent, layout.parent);
			let on_left = link(grand, layout.left) == parent;
			let uncle = link(grand, if on_left { layout.right } else { layout.left });
			if self.color(uncle) == RED {
				self.set_color(parent, BLACK);
				self.set_color(uncle, BLACK);
				self.set_color(grand, RED);
				z = grand;
				continue;
			}
			if z == link(parent, if on_left { layout.right } else { layout.left }) {
				z = parent;
				self.rotate(z, on_left);
			}
			let parent = link(z, layout.parent);
			let grand = link(parent, layout.parent);
			self.set_color(parent, BLACK);
			self.set_color(grand, RED);
			self.rotate(grand, !on_left);
		}
		self.set_color(self.root(), BLACK);
	}
}

pub struct Repointed {
	pub appearances: Vec<u32>,
	pub counts: HashMap<u32, u32>,
	pub pointers: usize,
	pub warnings: Vec<String>
}

pub unsafe fn repoint(mappings: &[(u32, u32)]) -> Result<Repointed, String> {
	let tables = tables()?;
	let mut new_of: HashMap<u32, u32> = HashMap::new();
	for &(old, new) in mappings {
		if old != new {
			new_of.entry(old).or_insert(new);
		}
	}
	unsafe {
		let appearances = Appearances::new(tables)?;
		appearances.check().map_err(unexpected)?;
		let layout = appearances.layout();
		let points = |node: *mut u8, field: PointerField| -> Option<u32> {
			if *node.add(field.tag) != RESOURCE_TAG {
				return None;
			}
			new_of.get(&*(node.add(field.data) as *const u32)).copied()
		};
		let changing: Vec<*mut u8> = appearances
			.live()
			.filter(|&node| {
				new_of.contains_key(&*(node.add(layout.icon) as *const u32)) || layout.pointers.iter().any(|&field| points(node, field).is_some())
			})
			.collect();
		if changing.is_empty() {
			return Ok(Repointed {
				appearances: vec![],
				counts: HashMap::new(),
				pointers: 0,
				warnings: vec![]
			});
		}
		let shown_in = appearances.shown_in();

		let tree = appearances.tree as *mut u8;
		for &node in &changing {
			let unlinked = (tables.unlink)(tree, node);
			if appearances.color(unlinked) != RED {
				(tables.rebalance)(tree, unlinked);
			}
		}
		let mut counts: HashMap<u32, u32> = HashMap::new();
		let mut pointers = 0;
		for &node in &changing {
			let icon = node.add(layout.icon) as *mut u32;
			let mut to = None;
			if let Some(&new) = new_of.get(&*icon) {
				*icon = new;
				to = Some(new);
			}
			for field in layout.pointers {
				if let Some(new) = points(node, field) {
					*(node.add(field.data) as *mut u32) = new;
					pointers += 1;
					to = to.or(Some(new));
				}
			}
			if let Some(to) = to {
				*counts.entry(to).or_default() += 1;
			}
		}
		for node in appearances.bounds_order(&changing, &shown_in) {
			(tables.bounds)(node);
		}
		let mut warnings = vec![];
		for &node in &changing {
			appearances.insert(node);
			if let Some(same) = appearances.equal_neighbour(node) {
				warnings.push(format!(
					"appearance {} now duplicates appearance {}, keeping both IDs with their existing client appearances",
					appearances.node_id(node),
					appearances.node_id(same)
				));
			}
		}
		if let Err(why) = appearances.check() {
			warnings.push(format!(
				"appearance-tree validation failed after reload ({why}). Restart the world to avoid incorrect behavior."
			));
		}
		Ok(Repointed {
			appearances: changing.iter().map(|&node| appearances.node_id(node)).collect(),
			counts,
			pointers,
			warnings
		})
	}
}

impl Appearances<'_> {
	unsafe fn shown_in(&self) -> HashMap<u32, Vec<*mut u8>> {
		let layout = self.layout();
		let mut shown_in: HashMap<u32, Vec<*mut u8>> = HashMap::new();
		for node in self.live() {
			let mut shown: Vec<u32> = [layout.overlays, layout.underlays]
				.iter()
				.flat_map(|&list| crate::runtime_tables::misc_words(*(node.add(list) as *const u32)).unwrap_or_default())
				.collect();
			shown.sort_unstable();
			shown.dedup();
			for id in shown {
				shown_in.entry(id).or_default().push(node);
			}
		}
		shown_in
	}

	unsafe fn bounds_order(&self, changed: &[*mut u8], shown_in: &HashMap<u32, Vec<*mut u8>>) -> Vec<*mut u8> {
		let id = |node: *mut u8| self.node_id(node);
		let mut affected: Vec<*mut u8> = changed.to_vec();
		let mut seen: HashSet<*mut u8> = affected.iter().copied().collect();
		let mut at = 0;
		while at < affected.len() {
			for &parent in shown_in.get(&id(affected[at])).into_iter().flatten() {
				if seen.insert(parent) {
					affected.push(parent);
				}
			}
			at += 1;
		}
		let mut waiting: HashMap<*mut u8, usize> = affected.iter().map(|&node| (node, 0)).collect();
		for &node in &affected {
			for &parent in shown_in.get(&id(node)).into_iter().flatten() {
				*waiting.get_mut(&parent).unwrap() += 1;
			}
		}
		let mut ready: Vec<*mut u8> = affected.iter().copied().filter(|node| waiting[node] == 0).collect();
		let mut order = Vec::with_capacity(affected.len());
		while let Some(node) = ready.pop() {
			order.push(node);
			for &parent in shown_in.get(&id(node)).into_iter().flatten() {
				let count = waiting.get_mut(&parent).unwrap();
				*count -= 1;
				if *count == 0 {
					ready.push(parent);
				}
			}
		}
		if order.len() < affected.len() {
			let placed: HashSet<*mut u8> = order.iter().copied().collect();
			order.extend(affected.iter().copied().filter(|node| !placed.contains(node)));
		}
		order
	}

	unsafe fn equal_neighbour(&self, node: *mut u8) -> Option<*mut u8> {
		let layout = self.layout();
		[link(node, layout.smaller), link(node, layout.larger)]
			.into_iter()
			.find(|&other| !other.is_null() && self.compare(node, other) == 0)
	}
}

pub unsafe fn resend(appearances: &[u32]) -> Result<usize, String> {
	let tables = tables()?;
	if appearances.is_empty() {
		return Ok(0);
	}
	unsafe {
		let count = *(tables.connection_count as *const u16) as u32;
		let connections = *(tables.connections as *const *const *mut u8);
		let mut reached = 0;
		for connection in 0..count {
			if connections.is_null() || (*connections.add(connection as usize)).is_null() {
				continue;
			}
			for &id in appearances {
				send(tables.send, connection, id);
			}
			reached += 1;
		}
		Ok(reached)
	}
}

#[cfg(windows)]
unsafe fn send(function: usize, connection: u32, appearance: u32) {
	let send: extern "cdecl" fn(u32, u32, i32) = std::mem::transmute(function);
	send(connection, appearance, 1);
}

#[cfg(unix)]
unsafe fn send(function: usize, connection: u32, appearance: u32) {
	std::arch::asm!(
		"mov edi, esp",
		"and esp, -16",
		"call {function}",
		"mov esp, edi",
		function = in(reg) function,
		out("edi") _,
		inout("eax") connection => _,
		inout("edx") appearance => _,
		inout("ecx") 1u32 => _,
		clobber_abi("C"),
	);
}

#[cfg(test)]
mod tests {
	use byond_scan::AddressRange;

	use super::*;

	const CODE_START: usize = 0x1000;
	const RDATA_START: usize = 0x2000;
	const DATA_START: usize = 0x3000;
	const SEND_ADDR: usize = CODE_START + 0x10;
	const COMPARE_ADDR: usize = CODE_START + 0x20;
	const UNLINK_ADDR: usize = CODE_START + 0x30;
	const REBALANCE_ADDR: usize = CODE_START + 0x40;
	const BOUNDS_ADDR: usize = CODE_START + 0x50;
	const MANAGER_GLOBAL_ADDR: usize = DATA_START + 0x10;
	const CONNECTION_COUNT_ADDR: usize = DATA_START + 0x20;
	const CONNECTIONS_ADDR: usize = DATA_START + 0x30;

	#[repr(align(4))]
	struct Aligned<const N: usize>([u8; N]);

	impl<const N: usize> Aligned<N> {
		const fn zeroed() -> Self {
			Self([0; N])
		}

		const fn as_mut_ptr(&mut self) -> *mut u8 {
			self.0.as_mut_ptr()
		}
	}

	fn synthetic_module(image: Vec<u8>) -> Module {
		static EXEC: [AddressRange; 1] = [AddressRange::new(CODE_START, 0x1000)];
		static WRITABLE: [AddressRange; 1] = [AddressRange::new(DATA_START, 0x1000)];
		Module::from_parts_with_ranges(0, CODE_START, Box::leak(image.into_boxed_slice()), &EXEC, &WRITABLE)
	}

	const fn valid_resolved(layout: AppearanceLayout) -> ResolvedAppearance {
		ResolvedAppearance {
			manager_global: MANAGER_GLOBAL_ADDR,
			connection_count: CONNECTION_COUNT_ADDR,
			connections: CONNECTIONS_ADDR,
			send: SEND_ADDR,
			compare: COMPARE_ADDR,
			unlink: UNLINK_ADDR,
			rebalance: REBALANCE_ADDR,
			bounds: BOUNDS_ADDR,
			layout
		}
	}

	#[cfg(unix)]
	extern "C" fn compare_by_id(a: *const u8, b: *const u8) -> i32 {
		unsafe {
			let a_id = *(a.add(ID) as *const u32) as i32;
			let b_id = *(b.add(ID) as *const u32) as i32;
			a_id - b_id
		}
	}

	#[cfg(windows)]
	extern "thiscall" fn compare_by_id(a: *const u8, b: *const u8) -> i32 {
		unsafe {
			let a_id = *(a.add(ID) as *const u32) as i32;
			let b_id = *(b.add(ID) as *const u32) as i32;
			a_id - b_id
		}
	}

	#[cfg(unix)]
	extern "C" fn dummy_tree_fn(_tree: *mut u8, node: *mut u8) -> *mut u8 {
		node
	}

	#[cfg(windows)]
	extern "thiscall" fn dummy_tree_fn(_tree: *mut u8, node: *mut u8) -> *mut u8 {
		node
	}

	#[cfg(unix)]
	extern "C" fn dummy_bounds(_node: *mut u8) {}

	#[cfg(windows)]
	extern "thiscall" fn dummy_bounds(_node: *mut u8) {}

	fn synthetic_tables(manager_global: *mut *mut u8, layout: AppearanceLayout) -> Tables {
		Tables {
			manager_global: manager_global as usize,
			connection_count: 1,
			connections: 1,
			send: 1,
			compare: compare_by_id,
			unlink: dummy_tree_fn,
			rebalance: dummy_tree_fn,
			bounds: dummy_bounds,
			layout
		}
	}

	#[test]
	fn valid_layouts_pass_for_515_516_and_newer_builds() {
		let module = synthetic_module(vec![0x90; 0x3000]);
		for build in [
			builds::FIRST_515,
			1647,
			builds::FIRST_516,
			builds::NEWEST_CHECKED,
			builds::NEWEST_CHECKED + 100
		] {
			let resolved = valid_resolved(AppearanceLayout::expected(build));
			assert_eq!(validate_symbols(&module, &resolved, build), Ok(()));
		}
	}

	#[test]
	fn shifted_node_and_payload_offsets_are_rejected() {
		let build = builds::NEWEST_CHECKED;
		let mut shifted_icon = AppearanceLayout::expected(build);
		shifted_icon.icon += 4;
		assert!(shifted_icon.validate(build).unwrap_err().contains("icon"));

		let mut shifted_overlays = AppearanceLayout::expected(build);
		shifted_overlays.overlays += 0x20;
		assert!(shifted_overlays.validate(build).unwrap_err().contains("overlays"));

		let mut shifted_underlays = AppearanceLayout::expected(build);
		shifted_underlays.underlays += 0x20;
		assert!(shifted_underlays.validate(build).unwrap_err().contains("underlays"));

		let mut shifted_id = AppearanceLayout::expected(build);
		shifted_id.id += 0x10;
		assert!(shifted_id.validate(build).unwrap_err().contains("node ID"));

		let mut shifted_color = AppearanceLayout::expected(build);
		shifted_color.color += 4;
		assert!(shifted_color.validate(build).unwrap_err().contains("node color"));

		let mut wrong_series_pointers = AppearanceLayout::expected(builds::FIRST_515);
		assert!(wrong_series_pointers.validate(build).unwrap_err().contains("mouse pointers"));

		wrong_series_pointers = AppearanceLayout::expected(builds::FIRST_516);
		assert!(wrong_series_pointers.validate(builds::FIRST_515).unwrap_err().contains("mouse pointers"));
	}

	#[test]
	fn swapped_links_are_rejected() {
		let build = builds::NEWEST_CHECKED;
		let mut swapped_children = AppearanceLayout::expected(build);
		std::mem::swap(&mut swapped_children.left, &mut swapped_children.right);
		assert!(swapped_children.validate(build).unwrap_err().contains("left link"));

		let mut swapped_threads = AppearanceLayout::expected(build);
		std::mem::swap(&mut swapped_threads.larger, &mut swapped_threads.smaller);
		assert!(swapped_threads.validate(build).unwrap_err().contains("larger link"));
	}

	#[test]
	fn wrong_pointer_stride_and_data_offset_are_rejected() {
		let build = builds::NEWEST_CHECKED;
		let mut bad_stride = AppearanceLayout::expected(build);
		bad_stride.pointers[1] = PointerField { tag: 0x80, data: 0x84 };
		bad_stride.pointers[2] = PointerField { tag: 0x88, data: 0x8C };
		assert!(bad_stride.validate(build).unwrap_err().contains("by 8 bytes"));

		let mut bad_data = AppearanceLayout::expected(build);
		bad_data.pointers[2].data += 4;
		assert!(bad_data.validate(build).unwrap_err().contains("by 4 bytes"));
	}

	#[test]
	fn overlapping_and_unaligned_fields_are_rejected() {
		let build = builds::NEWEST_CHECKED;
		let mut overlapping = AppearanceLayout::expected(build);
		overlapping.overlays = overlapping.icon;
		assert!(overlapping.validate(build).unwrap_err().contains("overlaps"));

		let mut unaligned = AppearanceLayout::expected(build);
		unaligned.icon += 1;
		assert!(unaligned.validate(build).unwrap_err().contains("aligned"));

		let mut overlapping_manager = AppearanceLayout::expected(build);
		overlapping_manager.manager_table = overlapping_manager.manager_tree + 8;
		assert!(overlapping_manager.validate(build).unwrap_err().contains("overlaps"));
	}

	#[test]
	fn mismatched_manager_fields_are_rejected() {
		let build = builds::NEWEST_CHECKED;
		let mut bad_tree = AppearanceLayout::expected(build);
		bad_tree.manager_tree = 0x18;
		assert!(bad_tree.validate(build).unwrap_err().contains("manager tree"));

		let mut bad_table = AppearanceLayout::expected(build);
		bad_table.manager_table = 0x48;
		assert!(bad_table.validate(build).unwrap_err().contains("manager table"));

		let mut bad_capacity = AppearanceLayout::expected(build);
		bad_capacity.manager_capacity = 0x48;
		assert!(bad_capacity.validate(build).unwrap_err().contains("manager capacity"));
	}

	#[test]
	fn duplicate_or_null_unlink_and_rebalance_are_rejected() {
		let build = builds::NEWEST_CHECKED;
		let module = synthetic_module(vec![0x90; 0x3000]);
		let mut dup = valid_resolved(AppearanceLayout::expected(build));
		dup.rebalance = dup.unlink;
		assert!(validate_symbols(&module, &dup, build).unwrap_err().contains("distinguish"));

		let mut null_unlink = valid_resolved(AppearanceLayout::expected(build));
		null_unlink.unlink = 0;
		assert!(validate_symbols(&module, &null_unlink, build).unwrap_err().contains("null"));

		let mut null_rebalance = valid_resolved(AppearanceLayout::expected(build));
		null_rebalance.rebalance = 0;
		assert!(validate_symbols(&module, &null_rebalance, build).unwrap_err().contains("null"));
	}

	#[test]
	fn non_executable_callable_symbols_are_rejected() {
		let build = builds::NEWEST_CHECKED;
		let mut image = vec![0x90; 0x3000];
		let win_rebalance_bytes = [
			0x55, 0x8B, 0xEC, 0x6A, 0xFF, 0x68, 0x00, 0x00, 0x00, 0x00, 0x64, 0xA1, 0x00, 0x00, 0x00, 0x00, 0x50, 0x51, 0x53, 0x56, 0x57, 0xA1, 0x00,
			0x00, 0x00, 0x00, 0x33, 0xC5, 0x50, 0x8D, 0x45, 0xF4, 0x64, 0xA3, 0x00, 0x00, 0x00, 0x00, 0x8B, 0xD9, 0x8B, 0x43, 0x1C, 0x85, 0xC0, 0x75,
			0x29, 0x68, 0xF0, 0x00, 0x00, 0x00
		];
		let rdata_off = RDATA_START - CODE_START;
		image[rdata_off..rdata_off + win_rebalance_bytes.len()].copy_from_slice(&win_rebalance_bytes);
		let module = synthetic_module(image);
		let matched_in_rdata = registry::resolve(&module, Platform::Windows, (516, build), "appearance_tree_rebalance").unwrap();
		assert_eq!(matched_in_rdata, RDATA_START);

		let mut in_rdata = valid_resolved(AppearanceLayout::expected(build));
		in_rdata.rebalance = matched_in_rdata;
		assert!(validate_symbols(&module, &in_rdata, build)
			.unwrap_err()
			.contains("not in an executable section"));

		for mutate in [
			|r: &mut ResolvedAppearance| r.send = RDATA_START,
			|r: &mut ResolvedAppearance| r.compare = RDATA_START,
			|r: &mut ResolvedAppearance| r.unlink = RDATA_START,
			|r: &mut ResolvedAppearance| r.bounds = RDATA_START
		] {
			let mut bad = valid_resolved(AppearanceLayout::expected(build));
			mutate(&mut bad);
			assert!(validate_symbols(&module, &bad, build)
				.unwrap_err()
				.contains("not in an executable section"));
		}
	}

	#[test]
	fn non_executable_layout_recipe_is_rejected() {
		let build = builds::NEWEST_CHECKED;
		let win_pointers_bytes = [
			0x0F, 0xBE, 0x47, 0x52, 0x0F, 0xBE, 0x56, 0x52, 0x2B, 0xD0, 0x0F, 0x85, 0x00, 0x00, 0x00, 0x00, 0x0F, 0xBE, 0x47, 0x53, 0x0F, 0xBE, 0x56,
			0x53, 0x2B, 0xD0, 0x0F, 0x85, 0x00, 0x00, 0x00, 0x00, 0xFF, 0x76, 0x7C, 0xFF, 0x76, 0x78
		];

		let mut rdata_image = vec![0x90; 0x3000];
		let rdata_off = RDATA_START - CODE_START;
		rdata_image[rdata_off..rdata_off + win_pointers_bytes.len()].copy_from_slice(&win_pointers_bytes);
		let rdata_module = synthetic_module(rdata_image);
		assert_eq!(
			registry::resolve(&rdata_module, Platform::Windows, (516, build), "appearance_pointer_0_data"),
			Ok(0x7C)
		);
		assert_eq!(
			registry::resolve(&rdata_module, Platform::Windows, (516, build), "appearance_pointer_0_tag"),
			Ok(0x78)
		);
		assert!(
			resolve_executable(&rdata_module, Platform::Windows, (516, build), "appearance_pointer_0_data")
				.unwrap_err()
				.contains("not in an executable section")
		);
		assert!(
			resolve_executable(&rdata_module, Platform::Windows, (516, build), "appearance_pointer_0_tag")
				.unwrap_err()
				.contains("not in an executable section")
		);

		let mut code_image = vec![0x90; 0x3000];
		code_image[0x200..0x200 + win_pointers_bytes.len()].copy_from_slice(&win_pointers_bytes);
		let code_module = synthetic_module(code_image);
		assert_eq!(
			resolve_executable(&code_module, Platform::Windows, (516, build), "appearance_pointer_0_data"),
			Ok(0x7C)
		);
		assert_eq!(
			resolve_executable(&code_module, Platform::Windows, (516, build), "appearance_pointer_0_tag"),
			Ok(0x78)
		);
	}

	#[test]
	fn non_writable_misaligned_truncated_or_overlapping_globals_are_rejected() {
		let build = builds::NEWEST_CHECKED;
		let module = synthetic_module(vec![0x90; 0x3000]);

		let mut in_rdata = valid_resolved(AppearanceLayout::expected(build));
		in_rdata.manager_global = RDATA_START;
		assert!(validate_symbols(&module, &in_rdata, build)
			.unwrap_err()
			.contains("not within a writable section"));

		let mut in_code = valid_resolved(AppearanceLayout::expected(build));
		in_code.manager_global = CODE_START + 0x100;
		assert!(validate_symbols(&module, &in_code, build)
			.unwrap_err()
			.contains("not within a writable section"));

		for mutate in [
			|r: &mut ResolvedAppearance| r.manager_global = DATA_START + 0x11,
			|r: &mut ResolvedAppearance| r.connection_count = DATA_START + 0x22,
			|r: &mut ResolvedAppearance| r.connections = DATA_START + 0x33,
			|r: &mut ResolvedAppearance| r.manager_global = DATA_START + 0x0FFF
		] {
			let mut misaligned = valid_resolved(AppearanceLayout::expected(build));
			mutate(&mut misaligned);
			assert!(validate_symbols(&module, &misaligned, build).unwrap_err().contains("4-byte aligned"));
		}

		static EXEC: [AddressRange; 1] = [AddressRange::new(CODE_START, 0x1000)];
		static SHORT_WRITABLE: [AddressRange; 1] = [AddressRange::new(DATA_START, 0x0042)];
		let short_module = Module::from_parts_with_ranges(0, CODE_START, Box::leak(vec![0x90; 0x3000].into_boxed_slice()), &EXEC, &SHORT_WRITABLE);
		for mutate in [
			|r: &mut ResolvedAppearance| r.manager_global = DATA_START + 0x0040,
			|r: &mut ResolvedAppearance| r.connection_count = DATA_START + 0x0040,
			|r: &mut ResolvedAppearance| r.connections = DATA_START + 0x0040
		] {
			let mut truncated = valid_resolved(AppearanceLayout::expected(build));
			mutate(&mut truncated);
			assert!(validate_symbols(&short_module, &truncated, build)
				.unwrap_err()
				.contains("not within a writable section"));
		}

		let mut collides_count = valid_resolved(AppearanceLayout::expected(build));
		collides_count.manager_global = collides_count.connection_count;
		assert!(validate_symbols(&module, &collides_count, build).unwrap_err().contains("overlaps"));

		let mut collides_connections = valid_resolved(AppearanceLayout::expected(build));
		collides_connections.manager_global = collides_connections.connections;
		assert!(validate_symbols(&module, &collides_connections, build).unwrap_err().contains("overlaps"));

		let mut same_connections = valid_resolved(AppearanceLayout::expected(build));
		same_connections.connections = same_connections.connection_count;
		assert!(validate_symbols(&module, &same_connections, build).unwrap_err().contains("overlaps"));
	}

	#[test]
	fn fabricated_newer_build_cannot_bypass_validation() {
		let future_build = builds::NEWEST_CHECKED + 250;
		let module = synthetic_module(vec![0x90; 0x3000]);
		let mut shifted = valid_resolved(AppearanceLayout::expected(future_build));
		shifted.layout.pointers[0].tag += 4;
		shifted.layout.pointers[0].data += 4;
		shifted.layout.pointers[1].tag += 4;
		shifted.layout.pointers[1].data += 4;
		shifted.layout.pointers[2].tag += 4;
		shifted.layout.pointers[2].data += 4;
		assert!(validate_symbols(&module, &shifted, future_build).is_err());

		let mut dup = valid_resolved(AppearanceLayout::expected(future_build));
		dup.rebalance = dup.unlink;
		assert!(validate_symbols(&module, &dup, future_build).is_err());

		let valid = valid_resolved(AppearanceLayout::expected(future_build));
		assert!(validate_symbols(&module, &valid, future_build).is_ok());

		let empty = Module::from_parts(0, 0x1000, &[0x90]);
		assert!(check_module(&empty, Platform::Linux, (516, future_build)).is_err());
		assert!(check_module(&empty, Platform::Windows, (516, future_build)).is_err());
	}

	#[test]
	fn uninitialized_table_cyclic_links_and_dangling_largest_thread_are_rejected() {
		let layout = AppearanceLayout::expected(builds::NEWEST_CHECKED);
		let mut manager = Aligned::<0x80>::zeroed();
		unsafe {
			*(manager.as_mut_ptr().add(layout.manager_capacity) as *mut u32) = 4;
		}
		let mut manager_ptr = manager.as_mut_ptr();
		let tables = synthetic_tables(&mut manager_ptr, layout);
		unsafe {
			assert!(Appearances::new(&tables).err().unwrap().contains("appearance table"));
		}

		let mut node = Aligned::<0x90>::zeroed();
		let node_ptr = node.as_mut_ptr();
		let mut table_entries = [node_ptr];
		unsafe {
			*(node_ptr.add(layout.id) as *mut u32) = 0;
			set_color_at(node_ptr, layout.color, BLACK);
			set_link(node_ptr, layout.left, node_ptr);
			let tree = manager.as_mut_ptr().add(layout.manager_tree) as *mut *mut u8;
			*tree = node_ptr;
			*tree.add(1) = node_ptr;
			*tree.add(2) = node_ptr;
			*(manager.as_mut_ptr().add(layout.manager_table) as *mut *mut *mut u8) = table_entries.as_mut_ptr();
			*(manager.as_mut_ptr().add(layout.manager_capacity) as *mut u32) = 1;
			let appearances = Appearances::new(&tables).unwrap();
			assert!(appearances.check().unwrap_err().contains("maximum red-black depth"));

			set_link(node_ptr, layout.left, std::ptr::null_mut());
			assert!(appearances.check().is_ok());

			set_link(node_ptr, layout.larger, node_ptr);
			assert!(appearances.check().unwrap_err().contains("threaded list"));
			set_link(node_ptr, layout.larger, std::ptr::null_mut());
			assert!(appearances.check().is_ok());

			let mut blank = Aligned::<0x90>::zeroed();
			let blank_ptr = blank.as_mut_ptr();
			*(blank_ptr.add(layout.id) as *mut u32) = UNUSED_ID as u32;
			set_color_at(blank_ptr, layout.color, RED);
			set_link(blank_ptr, layout.parent, node_ptr);
			set_link(blank_ptr, layout.smaller, node_ptr);
			set_link(node_ptr, layout.right, blank_ptr);
			set_link(node_ptr, layout.larger, blank_ptr);
			*tree.add(2) = blank_ptr;
			assert!(appearances.check().is_ok());

			set_link(blank_ptr, layout.larger, blank_ptr);
			assert!(appearances.check().unwrap_err().contains("threaded list"));
			set_link(blank_ptr, layout.larger, std::ptr::null_mut());

			set_link(blank_ptr, layout.right, blank_ptr);
			set_link(node_ptr, layout.parent, blank_ptr);
			set_link(blank_ptr, layout.parent, node_ptr);
			assert!(appearances.check().is_err());
		}
	}
}
