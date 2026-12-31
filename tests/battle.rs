use clock_step::{check_hold, run, Inputs, Reflex};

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
