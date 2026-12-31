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

## Permit and request

`actuate` is true only when there is no active hold, `request` is true, and `permit` is true. The hold wins over both.

## Composition

A typical caller:

1. Lift and query to decide whether the current sample is allowed.
2. Check a frozen predicate if the allow rule is Boolean.
3. Feed that Boolean in as `permit`.
4. Run the hold.
5. Check the trace.

Each step can fail on its own. A hold pass does not repair a bad permit.
