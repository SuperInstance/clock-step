# clock-step guide

## The hold window

The window includes the fault tick. For `hold_ticks = 3`:

| Tick | Input | Actuate |
|---|---|---|
| 1 | request and permit, no fault | true |
| 2 | fault | false |
| 3 | fault clear | false |
| 4 | fault clear | false |
| 5 | fault clear | true |

A second fault inside the window starts a new window at that fault.

## Why the checker is separate

The step function is the implementation. The checker is the property. If a later change makes `step` actuate during the hold, `check_hold` still fails. Testing the implementation only against itself would miss that.

`check_hold` does not call `Reflex::step`. It reads the recorded inputs and outputs.

## The C step

`export_c(name, hold_ticks)` writes a `stdint` state struct `{name}_state` and a function `{name}_step`. That C function is the step. It follows the same hold rule as `Reflex::step`, including saturating `tick` at `UINT32_MAX`, and `hold_ticks = 0` still blocking only the fault tick.

The C fragment is self-contained. It includes `stdint.h` and the `{name}_state` typedef, so a caller that pastes it into one file can keep doing that. `export_c_header(name, hold_ticks)` writes the matching header: an include guard, `#include <stdint.h>`, the `{name}_state` struct, and the `{name}_step` prototype. A header makes the step callable: a second `.c` file includes the header, the fragment is compiled on its own, and the two objects are linked. Including the header twice in one file still compiles.

The C emitter does not prove the hold property by itself. `check_hold` remains the independent checker. A compiled C step can still be wrong if a later edit changes the emitted text. Record the outputs and pass them to `check_hold`. A matching C step does not prove the permit source or the tick length.

## Permit and request

`actuate` is true only when there is no active hold, `request` is true, and `permit` is true. The hold wins over both.

`check_hold` covers that actuation rule as well as the hold window. If an output is true and `request` is false, or `permit` is false, the checker returns a counterexample that names the missing input. Outputs that stay false while `request` or `permit` is false still pass.

## Tick and hold arithmetic

`Reflex::step` adds 1 to `tick` with saturating add. A state whose `tick` is already `u32::MAX` stays at `u32::MAX` on the next step.

`check_hold` adds the hold length to the fault tick with saturating add. A second fault with `hold_ticks = u32::MAX` stays defined: the blocked window ends at `u32::MAX` instead of panicking. Hold length itself is unchanged.

## Composition

A typical caller:

1. Lift and query to decide whether the current sample is allowed.
2. Check a frozen predicate if the allow rule is Boolean.
3. Feed that Boolean in as `permit`.
4. Run the hold.
5. Check the trace.

Each step can fail on its own. A hold pass does not repair a bad permit.
