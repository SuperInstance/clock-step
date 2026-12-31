# clock-step

`clock-step` is a synchronous hold. Each call to `Reflex::step` is one tick. A tick is whatever the caller supplies. The crate has no wall clock, no Prolog terms, and no hardware pins.

## Install

```sh
cargo add clock-step
```

Library name: `clock_step`.

## Level 1 — one hold

```rust
use clock_step::{run, Inputs, Reflex};

let reflex = Reflex::new(3);
let trace = [
    Inputs { fault: false, request: true, permit: true },
    Inputs { fault: true, request: true, permit: true },
    Inputs { fault: false, request: true, permit: true },
    Inputs { fault: false, request: true, permit: true },
    Inputs { fault: false, request: true, permit: true },
];
assert_eq!(run(&reflex, &trace), vec![true, false, false, false, true]);
```

`hold_ticks = 3` blocks the fault tick and the two ticks after it. Actuation returns on the third tick after the fault, if request and permit are still true.

## Level 2 — step by step

```rust
use clock_step::{Inputs, Reflex, State};

let reflex = Reflex::new(3);
let mut state = State::new();
state = reflex.step(state, Inputs { fault: false, request: true, permit: true });
assert!(state.actuate);
```

`State` carries `tick`, `hold_left`, and `actuate`. Start from `State::new()`. On a fault tick, `actuate` is false. A later fault restarts the hold from that new fault.

`hold_ticks = 0` still forces `actuate` false on the fault tick. The next tick may actuate.

## Level 3 — check a trace independently

`check_hold` does not call `Reflex::step`. It reads the inputs and the outputs you recorded. If a wiring ignores the hold and actuates through a fault window, the checker returns the first bad tick.

```rust
use clock_step::check_hold;

check_hold(3, &trace, &outputs).unwrap();
```

The battle tests run every 6-tick fault pattern with request and permit held true, and they require the checker to accept the reflex output. They also feed the checker a naive output that actuates during the hold, and they require a counterexample.

## Level 4 — where permit comes from

`permit` is an input. A caller may compute it with `frozen-guard` or with a `closed-kb` query. `clock-step` does not know which. If `permit` is false, `actuate` stays false even when there is no fault.

A passing hold check shows that this output trace stayed low through the fault window. It does not show that `permit` was the right policy, or that the tick was short enough for a real actuator.

## For agents

1. Choose `hold_ticks` and state the unit of a tick in the caller.
2. Run `step` or `run`.
3. Pass the same inputs and the recorded outputs to `check_hold`.
4. On `Err`, report `tick` and `reason`. Tick numbers start at 1.
5. Read [docs/guide.md](docs/guide.md) and [docs/agents.md](docs/agents.md).

## License

MIT OR Apache-2.0.
