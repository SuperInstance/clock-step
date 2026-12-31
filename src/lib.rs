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
    ///
    /// `tick` uses saturating add. Once it reaches `u32::MAX`, later ticks stay
    /// at `u32::MAX`. Hold length is unchanged.
    pub fn step(&self, state: State, input: Inputs) -> State {
        let tick = state.tick.saturating_add(1);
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

/// Check that actuation stays off on every fault tick and for `hold_ticks`
/// ticks starting at that fault, including the fault tick, and that a true
/// output occurs only when `request` and `permit` are both true.
///
/// `outputs[i]` is the actuation decided for `inputs[i]`. This function does
/// not call [`Reflex::step`].
///
/// `blocked_until` uses saturating add. When `hold_ticks` is large enough that
/// the window would pass `u32::MAX`, the window stays open through tick
/// `u32::MAX`.
pub fn check_hold(
    hold_ticks: u32,
    inputs: &[Inputs],
    outputs: &[bool],
) -> Result<(), Counterexample> {
    if inputs.len() != outputs.len() {
        return Err(Counterexample {
            tick: 0,
            reason: "trace length mismatch".into(),
        });
    }
    let mut blocked_until = 0u32;
    for (index, input) in inputs.iter().enumerate() {
        let tick = (index as u32).saturating_add(1);
        if outputs[index] && !input.request {
            return Err(Counterexample {
                tick,
                reason: "actuate true when request is false".into(),
            });
        }
        if outputs[index] && !input.permit {
            return Err(Counterexample {
                tick,
                reason: "actuate true when permit is false".into(),
            });
        }
        if input.fault {
            blocked_until = tick.saturating_add(hold_ticks.saturating_sub(1));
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

/// Emit a C step named `{name}_step` for `hold_ticks`.
///
/// The emitted function is the step: a fault clears actuation and starts the
/// window, a remaining hold decrements, and otherwise actuation is
/// `request && permit`. `tick` saturates at `UINT32_MAX`. The function uses no
/// heap and no wall clock.
///
/// The fragment stays self-contained, including the `{name}_state` typedef, so
/// callers that already compile it can keep doing that. [`export_c_header`]
/// emits the matching header for a separate translation unit.
///
/// This emitter does not prove the hold property. Recorded outputs still go
/// through [`check_hold`]. A matching C step does not prove the permit source
/// or the tick length.
///
/// `name` must be a C identifier that is not a C keyword.
pub fn export_c(name: &str, hold_ticks: u32) -> Result<String, String> {
    check_c_name(name)?;
    Ok(c_source(name, hold_ticks))
}

/// Emit a C header for `{name}_step`.
///
/// The header has an include guard, the `{name}_state` struct, and the
/// `{name}_step` prototype. A header makes the step callable: a second `.c`
/// file includes the header, the fragment from [`export_c`] is compiled on its
/// own, and the two objects are linked.
///
/// This header does not prove the hold property, the permit source, or the
/// tick length. Recorded outputs still go through [`check_hold`].
///
/// `name` must be a C identifier that is not a C keyword. `hold_ticks` is
/// recorded in a comment so the header names the same hold as the fragment.
pub fn export_c_header(name: &str, hold_ticks: u32) -> Result<String, String> {
    check_c_name(name)?;
    Ok(c_header(name, hold_ticks))
}

fn check_c_name(name: &str) -> Result<(), String> {
    let mut bytes = name.bytes();
    let Some(first) = bytes.next() else {
        return Err("name must be a C identifier".into());
    };
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return Err("name must be a C identifier".into());
    }
    if !bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err("name must be a C identifier".into());
    }
    if is_c_keyword(name) {
        return Err("name must be a C identifier".into());
    }
    Ok(())
}

fn is_c_keyword(name: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "_Alignas",
        "_Alignof",
        "_Atomic",
        "_Bool",
        "_Complex",
        "_Generic",
        "_Imaginary",
        "_Noreturn",
        "_Static_assert",
        "_Thread_local",
        "auto",
        "break",
        "case",
        "char",
        "const",
        "continue",
        "default",
        "do",
        "double",
        "else",
        "enum",
        "extern",
        "float",
        "for",
        "goto",
        "if",
        "inline",
        "int",
        "long",
        "register",
        "restrict",
        "return",
        "short",
        "signed",
        "sizeof",
        "static",
        "struct",
        "switch",
        "typedef",
        "union",
        "unsigned",
        "void",
        "volatile",
        "while",
    ];
    KEYWORDS.contains(&name)
}

fn c_source(name: &str, hold_ticks: u32) -> String {
    format!(
        "\
#include <stdint.h>

typedef struct {{
    uint32_t tick;
    uint32_t hold_left;
    int actuate;
}} {name}_state;

{name}_state {name}_step({name}_state state, int fault, int request, int permit)
{{
    if (state.tick < UINT32_MAX) {{
        state.tick = state.tick + 1u;
    }}
    if (fault) {{
        state.hold_left = {hold_ticks}u > 0u ? {hold_ticks}u - 1u : 0u;
        state.actuate = 0;
        return state;
    }}
    if (state.hold_left > 0u) {{
        state.hold_left = state.hold_left - 1u;
        state.actuate = 0;
        return state;
    }}
    state.hold_left = 0u;
    state.actuate = (request && permit) ? 1 : 0;
    return state;
}}
"
    )
}

/// Header for the C fragment. The step uses `uint32_t`, so this header
/// includes `stdint.h` and declares `{name}_state`.
fn c_header(name: &str, hold_ticks: u32) -> String {
    let guard = include_guard(name);
    format!(
        "\
#ifndef {guard}
#define {guard}

#include <stdint.h>

/* hold_ticks = {hold_ticks} */

typedef struct {{
    uint32_t tick;
    uint32_t hold_left;
    int actuate;
}} {name}_state;

{name}_state {name}_step({name}_state state, int fault, int request, int permit);

#endif /* {guard} */
"
    )
}

/// Include guard that stays a C identifier even when `name` starts with `_`.
fn include_guard(name: &str) -> String {
    let leading = name.bytes().take_while(|&b| b == b'_').count();
    let rest = name[leading..].to_ascii_uppercase();
    if leading == 0 {
        format!("CLOCK_STEP_{rest}_H")
    } else if rest.is_empty() {
        format!("CLOCK_STEP_{leading}UNDERSCORE_H")
    } else {
        format!("CLOCK_STEP_{leading}UNDERSCORE_{rest}_H")
    }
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

    #[test]
    fn header_declares_hold_step_with_an_include_guard() {
        let header = export_c_header("hold", 3).unwrap();
        assert!(header.contains("#ifndef CLOCK_STEP_HOLD_H"));
        assert!(header.contains("#define CLOCK_STEP_HOLD_H"));
        assert!(header.contains("#include <stdint.h>"));
        assert!(header.contains("} hold_state;"));
        assert!(header.contains(
            "hold_state hold_step(hold_state state, int fault, int request, int permit);"
        ));
        assert!(export_c_header("1hold", 3).is_err());
        assert!(export_c_header("int", 3).is_err());
        let fragment = export_c("hold", 3).unwrap();
        assert!(fragment.contains("typedef struct"));
        assert!(fragment.contains("hold_step("));
        assert!(!fragment.contains("#ifndef"));
    }
}
