# clock-step agent contract

## Call

- `Reflex::new(hold_ticks)`
- `Reflex::step(state, inputs) -> State`
- `run(&reflex, inputs) -> Vec<bool>`
- `check_hold(hold_ticks, inputs, outputs) -> Result<(), Counterexample>`

## Success

`check_hold` returns `Ok(())` when every output is false on a fault tick and throughout the hold window that starts at that fault.

## Failure

`Counterexample { tick, reason }`. Ticks start at 1. A length mismatch is also an error.

## Invariants

- The fault tick is inside the hold.
- `permit = false` prevents actuation.
- The checker does not call the step function.

## Out of scope

Wall-clock time, pin I/O, and policy checking.
