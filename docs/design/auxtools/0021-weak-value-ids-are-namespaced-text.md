# Weak value IDs are namespaced text

BYOND gives a newly created datum the ID of a datum deleted immediately before it, so a weak
reference cannot trust the datum ID alone. `WeakValue` instead marks each datum with an ID in
`__auxtools_weakref_id` and checks that ID on upgrade.

Every library linked with auxtools has its own issuer and writes to `__auxtools_weakref_id`, so each
issuer uses a random namespace and a library adopts any ID another library has already written. IDs
are stored as text rather than DM numbers because DM numbers are `f32` values and collide past 2^24.

`test_weak_values` only tests this because `create_datum_for_weak` creates a datum right after
`del_value` deletes one and receives its ID, so if BYOND stopped reusing the ID or another datum
were created in between, the test would still pass while checking nothing.

## Applies to

- `auxtools/src/weak_value.rs`: `Issuer`, `id_text`, `parse_id`, `id_of`, `WeakValue`
- `tests/auxtest/src/weak.rs`: `test_weak_values`
- `tests/auxtest_host/auxtest_host.dm`: `create_datum_for_weak`
