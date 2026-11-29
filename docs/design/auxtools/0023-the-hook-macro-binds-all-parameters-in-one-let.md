# Binding `#[hook]` parameters in a single `let`

The `#[hook]` attribute macro binds all parameters in a single tuple `let` statement, and they must
stay in one statement. Binding each parameter in its own `let` would let a parameter named `args`
shadow the argument vector before later parameter initializers read from it.

## Applies to

- `auxtools-impl/src/lib.rs`: `hook` attribute macro
