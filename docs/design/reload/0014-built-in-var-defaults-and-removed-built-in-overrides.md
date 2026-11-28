# Built-in variable defaults and removed built-in overrides

Most built-in variables are fields of a BYOND type record, whereas a few built-in types store
theirs as defaults in the variable table instead: `/sound`, `/particles`, `/exception`, `/regex`,
and `/icon`. Built-in variables of these variable-table types go into `Plan::var_defaults` like
other defaults, and the world copies an inherited default as a variable-table entry.

Once a built-in type overrides a built-in variable, its original default is no longer available at
runtime, and its parent's value can differ (for example, `mob` `layer` is `4`, while `movable`
`layer` is `3`). To recover these values, SpacemanDMM provides BYOND's original defaults via
`dreammaker::runtime_builtin_default`, including defaults BYOND sets only at runtime.

Removing a built-in default override therefore takes one of two paths:

- **Built-in types:** When a built-in type itself stops overriding a type-record variable:
  - If the type has its own built-in value for the variable and is one of the built-in types whose
    SpacemanDMM defaults were checked against DreamMaker (`/atom` and its subtypes, `/image`, and
    `/mutable_appearance`), the reload sets its original default on the type and on the subtypes
    that inherit it, the same way it applies a changed built-in default. The restored value applies
    only to new instances and emits a `BuiltinDefaultNewInstancesOnly` warning. If that default is
    not a constant the reload can set, the removal is refused as not restorable
    (`BuiltinDefaultNotRestorable`).
  - If the built-in type has no built-in value of its own for the variable (for example, `/obj`
    inherits `density` from `/atom`), the reload copies the running parent's value like any other
    type instead of restoring BYOND's original default, which would be wrong when a built-in
    ancestor still sets the variable in the project.
  - Other built-in types (such as `/client`, whose `view` defaults to `world.view`) are refused as
    not restorable (`BuiltinDefaultNotRestorable`).
- **Other types:** When any other type stops overriding a built-in variable's default, the reload
  copies the running parent's value to the type and the subtypes that inherit it
  (`Plan::builtin_inherited`), because that is the value they now inherit. `name` and `text` are
  excluded. For a type-record variable, the copied value applies only to new instances and emits a
  `BuiltinDefaultNewInstancesOnly` warning.

## Applies to

- `dmasm/reload/src/reload.rs`: `VAR_TABLE_BUILTINS`, `builtin_in_var_table`, `BuiltinInherited`,
  `inheriting`, `var_default`, `default_types`,
  `BUILTIN_DEFAULTS_CHECKED`, `builtin_defaults_checked`
