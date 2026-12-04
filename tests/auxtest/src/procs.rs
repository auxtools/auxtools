use auxtools::{internals::procs::ProcInternals, *};

#[hook("/proc/auxtest_procs")]
fn test_procs(byond: Byond) {
	let table_start = || byond.proc_by_id(ProcId::new(0)).unwrap().entry();

	let before: Vec<(Proc, Vec<u32>)> = (0..)
		.map_while(|id| byond.proc_by_id(ProcId::new(id)))
		.map(|proc| {
			let bytecode = proc.bytecode();
			(proc, bytecode)
		})
		.collect();
	let old_start = table_start();

	byond
		.proc("/proc/auxtest_grow_proc_table")
		.ok_or_else(|| runtime!("test_procs: /proc/auxtest_grow_proc_table not defined"))?
		.call(())?;

	if table_start() == old_start {
		return Err(runtime!("test_procs: the proc table never moved, so this checked nothing"));
	}

	for (proc, bytecode) in before {
		if proc.bytecode() != bytecode {
			return Err(runtime!(
				"test_procs: {} reads different bytecode after the proc table moved",
				proc.path()
			));
		}
	}

	byond.value(true)
}
