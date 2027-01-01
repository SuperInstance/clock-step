# clock-step

[Source](https://github.com/SuperInstance/clock-step) · [API docs](https://docs.rs/clock-step) · [crates.io](https://crates.io/crates/clock-step)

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

`tick` uses saturating add. Once `tick` reaches `u32::MAX`, later calls to `step` leave it at `u32::MAX`. Hold length is unchanged.

`hold_ticks = 0` still forces `actuate` false on the fault tick. The next tick may actuate.

## Level 3 — check a trace independently

`check_hold` does not call `Reflex::step`. It reads the inputs and the outputs you recorded. It returns the first bad tick when an output is true and `request` or `permit` is false, when a wiring ignores the hold and actuates through a fault window, or when an output is true on a fault tick.

A large `hold_ticks` uses saturating add when the checker computes the end of the window. If that end would pass `u32::MAX`, the window stays open through tick `u32::MAX`.

```rust
use clock_step::check_hold;

check_hold(3, &trace, &outputs).unwrap();
```

The battle tests run every 6-tick fault pattern with request and permit held true, and they require the checker to accept the reflex output. They also feed the checker a naive output that actuates during the hold, and they require a counterexample.

## Level 4 — where permit comes from

`permit` is an input. A caller may compute it with `frozen-guard` or with a `closed-kb` query. `clock-step` does not know which. If `permit` is false, `actuate` stays false even when there is no fault.

A passing hold check shows that this output trace stayed low through the fault window, and that every true output had both `request` and `permit` true. It does not show that `permit` was the right policy, or that the tick was short enough for a real actuator.

## Level 5 — emit a C step

```rust
use clock_step::{export_c, export_c_header};

let source = export_c("hold", 3).unwrap();
let header = export_c_header("hold", 3).unwrap();
```

`export_c` writes a `stdint` state struct and a function `hold_step`. That C function is the step. It uses the same hold rule as `Reflex::step`: a fault clears actuation and starts the window, a remaining hold decrements, and otherwise actuation is `request && permit`. `tick` saturates at `UINT32_MAX`. The function uses no heap and no wall clock.

The C fragment stays self-contained. Callers that already paste it into one file can keep doing that. `export_c_header` writes the matching header: an include guard, the `hold_state` struct, and the `hold_step` prototype. A header makes the step callable from another translation unit. Include the header, compile the fragment as its own file, and link the two.

`hold_ticks = 0` still forces `actuate` false on the fault tick. The next tick may actuate.

The name must be a C identifier: the first character is an ASCII letter or `_`, the rest are letters, digits, or `_`, and C keywords such as `int`, `if`, `unsigned`, `return`, and `static` are rejected.

The C emitter does not prove the hold property by itself. `check_hold` remains the independent checker. Record the C outputs and pass them to `check_hold`. A matching C step does not prove the permit source or the tick length.

## For agents

1. Choose `hold_ticks` and state the unit of a tick in the caller.
2. Run `step`, `run`, or the emitted C `name_step`. Include the header when the fragment is its own translation unit.
3. Pass the same inputs and the recorded outputs to `check_hold`.
4. On `Err`, report `tick` and `reason`. Tick numbers start at 1.
5. Read [docs/guide.md](docs/guide.md) and [docs/agents.md](docs/agents.md).

## Related crates

- [`frozen-guard`](https://crates.io/crates/frozen-guard): a source for `permit`, checked on every input
- [`closed-kb`](https://crates.io/crates/closed-kb): a source for `permit`, from facts and rules
- [`const-export`](https://crates.io/crates/const-export): also emits a C fragment with a header

## License

MIT OR Apache-2.0.
