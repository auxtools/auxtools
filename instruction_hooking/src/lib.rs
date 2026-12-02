pub mod disassemble_env;

use std::cell::UnsafeCell;

use auxtools::{internals::raw_types::procs::ExecutionContext, *};

pub trait InstructionHook {
	fn handle_instruction(&mut self, byond: Byond, ctx: *mut ExecutionContext);
}

static mut INSTRUCTION_HOOKS: UnsafeCell<Vec<Box<dyn InstructionHook>>> = UnsafeCell::new(Vec::new());

pub fn add_hook(_: Byond, hook: Box<dyn InstructionHook>) {
	unsafe {
		INSTRUCTION_HOOKS.get_mut().push(hook);
	}
}

pub fn hook_count(_: Byond) -> usize {
	unsafe { (*INSTRUCTION_HOOKS.get()).len() }
}

#[init(library)]
fn instruction_hooking_init(byond: Byond) -> Result<(), String> {
	auxtools::internals::instruction_hook::set_handler(byond, handle_instruction)
}

#[shutdown(world)]
fn instruction_hooking_shutdown(_: Byond) {
	unsafe {
		INSTRUCTION_HOOKS.get_mut().clear();
	}
}

fn handle_instruction(byond: Byond, ctx: *mut ExecutionContext) {
	unsafe {
		for hook in &mut *INSTRUCTION_HOOKS.get() {
			hook.handle_instruction(byond, ctx);
		}
	}
}
