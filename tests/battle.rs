use clock_step::{check_hold, export_c, export_c_header, run, Inputs, Reflex, State};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn sample(fault: bool, request: bool, permit: bool) -> Inputs {
    Inputs {
        fault,
        request,
        permit,
    }
}

#[test]
fn hold_zero_blocks_only_by_the_step_function_on_the_fault_tick() {
    let reflex = Reflex::new(0);
    let trace = [sample(true, true, true), sample(false, true, true)];
    let outputs = run(&reflex, &trace);
    assert_eq!(outputs, vec![false, true]);
}

#[test]
fn overlapping_faults_extend_the_window_from_the_latest_fault() {
    let reflex = Reflex::new(3);
    let trace = [
        sample(true, true, true),
        sample(false, true, true),
        sample(true, true, true),
        sample(false, true, true),
        sample(false, true, true),
        sample(false, true, true),
    ];
    let outputs = run(&reflex, &trace);
    assert_eq!(outputs, vec![false, false, false, false, false, true]);
    check_hold(3, &trace, &outputs).unwrap();
}

#[test]
fn permit_false_never_actuates() {
    let reflex = Reflex::new(2);
    let trace = [sample(false, true, false); 5];
    assert_eq!(run(&reflex, &trace), vec![false; 5]);
}

#[test]
fn checker_rejects_length_mismatch_and_fault_actuation() {
    let trace = [sample(true, true, true)];
    assert!(check_hold(1, &trace, &[]).is_err());
    assert!(check_hold(1, &trace, &[true]).is_err());
}

#[test]
fn exhaustive_short_traces_agree_with_the_checker() {
    let reflex = Reflex::new(3);
    for bits in 0..64u32 {
        let trace: Vec<Inputs> = (0..6)
            .map(|i| {
                let fault = bits & (1 << i) != 0;
                sample(fault, true, true)
            })
            .collect();
        let outputs = run(&reflex, &trace);
        check_hold(3, &trace, &outputs).unwrap_or_else(|err| {
            panic!("bits {bits}: tick {} {}", err.tick, err.reason);
        });
        for (input, output) in trace.iter().zip(outputs.iter()) {
            if input.fault {
                assert!(!output);
            }
        }
    }
}

#[test]
fn checker_rejects_actuation_when_request_is_false() {
    let trace = [sample(false, false, true); 3];
    let outputs = [true, true, true];
    let err = check_hold(3, &trace, &outputs).unwrap_err();
    assert_eq!(err.tick, 1);
    assert!(
        err.reason.contains("request"),
        "reason should name request: {}",
        err.reason
    );
}

#[test]
fn checker_rejects_actuation_when_permit_is_false() {
    let trace = [sample(false, true, false); 3];
    let outputs = [true, true, true];
    let err = check_hold(3, &trace, &outputs).unwrap_err();
    assert_eq!(err.tick, 1);
    assert!(
        err.reason.contains("permit"),
        "reason should name permit: {}",
        err.reason
    );
}

#[test]
fn hold_three_trace_still_passes_the_checker() {
    let reflex = Reflex::new(3);
    let trace = [
        sample(false, true, true),
        sample(true, true, true),
        sample(false, true, true),
        sample(false, true, true),
        sample(false, true, true),
    ];
    let outputs = run(&reflex, &trace);
    assert_eq!(outputs, vec![true, false, false, false, true]);
    check_hold(3, &trace, &outputs).unwrap();
}

#[test]
fn checker_rejects_naive_actuation_on_the_fault_tick() {
    let trace = [sample(true, true, true), sample(false, true, true)];
    let naive = [true, false];
    let err = check_hold(3, &trace, &naive).unwrap_err();
    assert_eq!(err.tick, 1);
}

#[test]
fn permit_false_with_outputs_all_false_still_passes() {
    let trace = [sample(false, true, false); 5];
    check_hold(3, &trace, &[false; 5]).unwrap();
}

#[test]
fn step_saturates_tick_at_u32_max() {
    let reflex = Reflex::new(3);
    let state = State {
        tick: u32::MAX,
        hold_left: 0,
        actuate: false,
    };
    let next = reflex.step(state, sample(false, true, true));
    assert_eq!(next.tick, u32::MAX);
    assert!(next.actuate);
}

#[test]
fn check_hold_does_not_panic_when_a_second_fault_uses_max_hold() {
    let trace = [sample(true, true, true), sample(true, true, true)];
    let outputs = [false, false];
    check_hold(u32::MAX, &trace, &outputs).unwrap();
}

#[test]
fn step_does_not_panic_when_a_second_fault_uses_max_hold() {
    let reflex = Reflex::new(u32::MAX);
    let mut state = State::new();
    state = reflex.step(state, sample(true, true, true));
    assert!(!state.actuate);
    state = reflex.step(state, sample(true, true, true));
    assert!(!state.actuate);
    assert_eq!(state.hold_left, u32::MAX.saturating_sub(1));
}

#[test]
fn export_c_rejects_names_that_are_not_c_identifiers() {
    assert!(export_c("1hold", 3).is_err());
    assert!(export_c("int", 3).is_err());
    assert!(export_c("if", 3).is_err());
    assert!(export_c("unsigned", 3).is_err());
    assert!(export_c("return", 3).is_err());
    assert!(export_c("static", 3).is_err());
    assert!(export_c("hold-step", 3).is_err());
    assert!(export_c("", 3).is_err());
    assert!(export_c("hold", 3).is_ok());
    assert!(export_c("_hold", 3).is_ok());
}

#[test]
fn emitted_c_matches_reflex_step_on_the_hold_traces() {
    let gcc = PathBuf::from("/usr/bin/gcc");
    assert!(
        gcc.is_file(),
        "gcc is missing at /usr/bin/gcc; C compilation was not run"
    );

    let hold3 = [
        sample(false, true, true),
        sample(true, true, true),
        sample(false, true, true),
        sample(false, true, true),
        sample(false, true, true),
    ];
    let hold0 = [sample(true, true, true), sample(false, true, true)];
    let permit0 = [sample(false, true, false); 3];
    let request0 = [sample(false, false, true); 3];

    let c_hold3 = compile_and_run("hold", 3, &hold3);
    assert_eq!(c_hold3, vec![1, 0, 0, 0, 1]);
    assert_eq!(c_hold3, rust_outputs(3, &hold3));
    check_hold(3, &hold3, &as_bools(&c_hold3)).unwrap();

    let c_hold0 = compile_and_run("hold0", 0, &hold0);
    assert_eq!(c_hold0, vec![0, 1]);
    assert_eq!(c_hold0, rust_outputs(0, &hold0));
    check_hold(0, &hold0, &as_bools(&c_hold0)).unwrap();

    let c_permit0 = compile_and_run("hold", 3, &permit0);
    assert_eq!(c_permit0, vec![0, 0, 0]);
    assert_eq!(c_permit0, rust_outputs(3, &permit0));
    check_hold(3, &permit0, &as_bools(&c_permit0)).unwrap();

    let c_request0 = compile_and_run("hold", 3, &request0);
    assert_eq!(c_request0, vec![0, 0, 0]);
    assert_eq!(c_request0, rust_outputs(3, &request0));
    check_hold(3, &request0, &as_bools(&c_request0)).unwrap();
}

#[test]
fn header_makes_the_c_step_callable() {
    let gcc = PathBuf::from("/usr/bin/gcc");
    assert!(
        gcc.is_file(),
        "gcc is missing at /usr/bin/gcc; C compilation was not run"
    );

    let hold3 = [
        sample(false, true, true),
        sample(true, true, true),
        sample(false, true, true),
        sample(false, true, true),
        sample(false, true, true),
    ];
    let permit0 = [sample(false, true, false); 3];
    let request0 = [sample(false, false, true); 3];

    let header = export_c_header("hold", 3).expect("valid C name");
    assert!(header.contains("#ifndef"));
    assert!(header.contains("hold_step"));
    assert!(export_c_header("1hold", 3).is_err());
    assert!(export_c_header("int", 3).is_err());

    let c_hold3 = compile_header_and_run("hold", 3, &hold3);
    assert_eq!(c_hold3, vec![1, 0, 0, 0, 1]);
    assert_eq!(c_hold3, rust_outputs(3, &hold3));
    check_hold(3, &hold3, &as_bools(&c_hold3)).unwrap();

    let c_permit0 = compile_header_and_run("hold", 3, &permit0);
    assert_eq!(c_permit0, vec![0, 0, 0]);
    check_hold(3, &permit0, &as_bools(&c_permit0)).unwrap();

    let c_request0 = compile_header_and_run("hold", 3, &request0);
    assert_eq!(c_request0, vec![0, 0, 0]);
    check_hold(3, &request0, &as_bools(&c_request0)).unwrap();
}

fn as_bools(outputs: &[i32]) -> Vec<bool> {
    outputs.iter().map(|&value| value != 0).collect()
}

fn rust_outputs(hold_ticks: u32, trace: &[Inputs]) -> Vec<i32> {
    let reflex = Reflex::new(hold_ticks);
    let mut state = State::new();
    let mut outputs = Vec::with_capacity(trace.len());
    for input in trace {
        state = reflex.step(state, *input);
        outputs.push(i32::from(state.actuate));
    }
    outputs
}

fn compile_and_run(name: &str, hold_ticks: u32, trace: &[Inputs]) -> Vec<i32> {
    let source = export_c(name, hold_ticks).expect("valid C name");
    let dir = test_dir(&format!("{name}_{hold_ticks}_{}", trace.len()));
    let _cleanup = Cleanup(dir.clone());
    let c_src = dir.join(format!("{name}.c"));
    let c_bin = dir.join(name);

    let mut driver = String::from("#include <stdio.h>\n");
    driver.push_str(&source);
    driver.push_str(&format!(
        "int main(void) {{\n    {name}_state state = {{0u, 0u, 0}};\n"
    ));
    for input in trace {
        driver.push_str(&format!(
            "    state = {name}_step(state, {}, {}, {});\n    printf(\"%d\\n\", state.actuate);\n",
            i32::from(input.fault),
            i32::from(input.request),
            i32::from(input.permit)
        ));
    }
    driver.push_str("    return 0;\n}\n");
    fs::write(&c_src, driver).unwrap();

    let compiled = Command::new("/usr/bin/gcc")
        .args(["-std=c11", "-O0", "-o"])
        .arg(&c_bin)
        .arg(&c_src)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "gcc failed: {}",
        String::from_utf8_lossy(&compiled.stderr)
    );

    let run = Command::new(&c_bin).output().unwrap();
    assert!(run.status.success(), "emitted C exited {}", run.status);
    String::from_utf8(run.stdout)
        .unwrap()
        .lines()
        .map(|line| line.parse::<i32>().unwrap())
        .collect()
}

fn compile_header_and_run(name: &str, hold_ticks: u32, trace: &[Inputs]) -> Vec<i32> {
    let source = export_c(name, hold_ticks).expect("valid C name");
    let header = export_c_header(name, hold_ticks).expect("valid C name");
    let dir = test_dir(&format!("header_{name}_{hold_ticks}_{}", trace.len()));
    let _cleanup = Cleanup(dir.clone());
    fs::write(dir.join(format!("{name}.h")), &header).unwrap();
    fs::write(dir.join(format!("{name}.c")), &source).unwrap();

    let mut driver = format!("#include \"{name}.h\"\n#include \"{name}.h\"\n#include <stdio.h>\n");
    driver.push_str(&format!(
        "int main(void) {{\n    {name}_state state = {{0u, 0u, 0}};\n"
    ));
    for input in trace {
        driver.push_str(&format!(
            "    state = {name}_step(state, {}, {}, {});\n    printf(\"%d\\n\", state.actuate);\n",
            i32::from(input.fault),
            i32::from(input.request),
            i32::from(input.permit)
        ));
    }
    driver.push_str("    return 0;\n}\n");
    fs::write(dir.join("main.c"), driver).unwrap();

    let c_bin = dir.join(format!("{name}_header"));
    let compiled = Command::new("/usr/bin/gcc")
        .args(["-std=c11", "-Werror", "-O0", "-o"])
        .arg(&c_bin)
        .arg(dir.join(format!("{name}.c")))
        .arg(dir.join("main.c"))
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "gcc -Werror failed: {}",
        String::from_utf8_lossy(&compiled.stderr)
    );

    let run = Command::new(&c_bin).output().unwrap();
    assert!(run.status.success(), "emitted C exited {}", run.status);
    String::from_utf8(run.stdout)
        .unwrap()
        .lines()
        .map(|line| line.parse::<i32>().unwrap())
        .collect()
}

fn test_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

struct Cleanup(PathBuf);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
