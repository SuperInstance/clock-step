# clock-step agent contract

## Call

- `Reflex::new(hold_ticks)`
- `Reflex::step(state, inputs) -> State`
- `run(&reflex, inputs) -> Vec<bool>`
- `check_hold(hold_ticks, inputs, outputs) -> Result<(), Counterexample>`
- `export_c(name, hold_ticks) -> Result<String, String>`
- `export_c_header(name, hold_ticks) -> Result<String, String>`

## Success

`check_hold` returns `Ok(())` when every output is false on a fault tick and throughout the hold window that starts at that fault, and when every true output has both `request` and `permit` true.

## Failure

`Counterexample { tick, reason }`. Ticks start at 1. A length mismatch is also an error. A true output with `request` false or `permit` false is a counterexample; the reason names request or permit.

## Invariants

- The fault tick is inside the hold.
- `permit = false` prevents actuation.
- `request = false` prevents actuation.
- The checker does not call the step function.
- `tick` saturates at `u32::MAX`. A saturated tick stays at `u32::MAX`.
- Hold-window arithmetic in `check_hold` saturates at `u32::MAX`. Hold length is unchanged.
- The C function from `export_c` is the step. `check_hold` remains the independent checker.
- The C emitter does not prove the hold property by itself.
- A header makes the step callable. A matching C step does not prove the permit source or the tick length.

## C export

`export_c` rejects a name that is not a C identifier, including names that start with a digit and C keywords such as `int`, `if`, `unsigned`, `return`, and `static`. The emitted function `{name}_step` uses no heap and no wall clock. `hold_ticks = 0` still forces actuation false on the fault tick. The fragment stays self-contained for callers that already compile it.

`export_c_header` uses the same name check. The header has an include guard, the `{name}_state` struct, and the `{name}_step` prototype. A header makes the step callable from another translation unit. Compile the fragment on its own, include the header in the caller, and link the two. A matching C step does not prove the permit source or the tick length. Record the C outputs and pass them to `check_hold`.

## Out of scope

Wall-clock time, pin I/O, and policy checking.

## Does not prove

A passing hold check does not prove that `permit` was the right policy, or that the tick was short enough for a real actuator. A matching C step does not prove the permit source or the tick length.
