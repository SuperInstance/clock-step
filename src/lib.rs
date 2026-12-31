//! Clocked hold reflex.
//!
//! A tick is one call to [`Reflex::step`]. The hold window includes the fault tick.
//!
//! ```
//! use clock_step::{run, Inputs, Reflex};
//!
//! let trace = [
//!     Inputs { fault: true, request: true, permit: true },
//!     Inputs { fault: false, request: true, permit: true },
//! ];
//! assert_eq!(run(&Reflex::new(2), &trace), vec![false, false]);
//! ```

#![forbid(unsafe_code)]

/// Inputs sampled for one tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inputs {
    pub fault: bool,
    pub request: bool,
    pub permit: bool,
}

/// State carried from one tick to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub tick: u32,
    pub hold_left: u32,
    pub actuate: bool,
}

impl State {
    pub fn new() -> Self {
        State {
            tick: 0,
            hold_left: 0,
            actuate: false,
        }
    }
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

/// Hold length in ticks, including the fault tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reflex {
    pub hold_ticks: u32,
}

/// First tick that violates the hold property.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Counterexample {
    pub tick: u32,
    pub reason: String,
}

impl Reflex {
    pub fn new(hold_ticks: u32) -> Self {
        Reflex { hold_ticks }
    }

    /// Advance one tick. The returned state is the state after this tick.
    pub fn step(&self, state: State, input: Inputs) -> State {
        let tick = state.tick + 1;
        if input.fault {
            return State {
                tick,
                hold_left: self.hold_ticks.saturating_sub(1),
                actuate: false,
            };
        }
        if state.hold_left > 0 {
            return State {
                tick,
                hold_left: state.hold_left - 1,
                actuate: false,
            };
        }
        State {
            tick,
            hold_left: 0,
            actuate: input.request && input.permit,
        }
    }
}

/// Check that `actuate` is false on every fault tick and for `hold_ticks`
/// ticks starting at that fault, including the fault tick.
///
/// `outputs[i]` is the actuation decided for `inputs[i]`.
pub fn check_hold(hold_ticks: u32, inputs: &[Inputs], outputs: &[bool]) -> Result<(), Counterexample> {
    if inputs.len() != outputs.len() {
        return Err(Counterexample {
            tick: 0,
            reason: "trace length mismatch".into(),
        });
    }
    let mut blocked_until = 0u32;
    for (index, input) in inputs.iter().enumerate() {
        let tick = (index as u32) + 1;
        if input.fault {
            blocked_until = tick + hold_ticks.saturating_sub(1);
        }
        if outputs[index] && tick <= blocked_until {
            return Err(Counterexample {
                tick,
                reason: "actuate stayed true inside the hold window".into(),
            });
        }
        if outputs[index] && input.fault {
            return Err(Counterexample {
                tick,
                reason: "actuate true on a fault tick".into(),
            });
        }
    }
    Ok(())
}

/// Run a reflex across a trace and return the actuation of each tick.
pub fn run(reflex: &Reflex, inputs: &[Inputs]) -> Vec<bool> {
    let mut state = State::new();
    let mut outputs = Vec::with_capacity(inputs.len());
    for input in inputs {
        state = reflex.step(state, *input);
        outputs.push(state.actuate);
    }
    outputs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inp(fault: bool, request: bool, permit: bool) -> Inputs {
        Inputs {
            fault,
            request,
            permit,
        }
    }

    #[test]
    fn hold_blocks_fault_tick_and_the_next_two() {
        let reflex = Reflex::new(3);
        let trace = [
            inp(false, true, true),
            inp(true, true, true),
            inp(false, true, true),
            inp(false, true, true),
            inp(false, true, true),
        ];
        let outputs = run(&reflex, &trace);
        assert_eq!(outputs, vec![true, false, false, false, true]);
        check_hold(3, &trace, &outputs).unwrap();
    }

    #[test]
    fn checker_catches_actuation_during_hold() {
        let trace = [
            inp(true, true, true),
            inp(false, true, true),
            inp(false, true, true),
        ];
        let bad = [false, true, false];
        let err = check_hold(3, &trace, &bad).unwrap_err();
        assert_eq!(err.tick, 2);
    }
}
