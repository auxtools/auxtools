use auxtools::{internals::raw_types, *};

pub struct DisassembleEnv;

impl dmasm_bytecode::disassembler::DisassembleEnv for DisassembleEnv {
	fn get_string_data(&mut self, index: u32) -> Option<Vec<u8>> {
		unsafe { Some(StringRef::from_id(raw_types::strings::StringId::new(index)).as_bytes().to_vec()) }
	}

	fn get_variable_name(&mut self, index: u32) -> Option<Vec<u8>> {
		unsafe { Some(StringRef::from_variable_id(raw_types::strings::VariableId(index)).as_bytes().to_vec()) }
	}

	fn get_proc_name(&mut self, index: u32) -> Option<String> {
		Proc::from_id(raw_types::procs::ProcId::new(index)).map(|x| x.path().to_owned())
	}

	fn value_to_string_data(&mut self, tag: u32, data: u32) -> Option<Vec<u8>> {
		unsafe {
			let value = Value::new(raw_types::values::ValueTag(tag as u8), raw_types::values::ValueData { id: data });
			match value.to_dmstring() {
				Ok(s) => Some(s.as_bytes().to_vec()),
				_ => None
			}
		}
	}
}
