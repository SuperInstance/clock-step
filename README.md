# clock-step

A synchronous step. Each call is one tick.

Inputs: `fault`, `request`, `permit`.
Output: `actuate`.

On a fault tick, `actuate` is false and the hold counter is set to `hold_ticks`. While the counter is nonzero, `actuate` stays false and the counter decreases. Otherwise `actuate` is `request && permit`.

`hold_ticks = 3` blocks the fault tick and the two ticks after it.

`check_hold` is independent of the step function. It reads a trace of inputs and outputs and returns the first tick where actuation is true during a fault or during the hold window.

This crate has no Prolog terms and no wall-clock time. A tick is whatever the caller supplies.
