//! Decides, purely, what a VM needs and what state it is in. No files, no processes: `main.rs`
//! gathers the facts and carries the decision out.
//!
//! The rules: a step whose result is there is skipped; the same generation is never started
//! twice, and a larger one is started when the unit is not active; nothing is stopped here, and
//! nothing is made for a VM that is on.
//! `running` in the facts is QMP saying so, which only counts while the unit is active.

use agent_protocol::VmState;

use crate::vm::VmSpec;

/// What is true of one VM now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Facts {
    pub(crate) has_disk: bool,
    pub(crate) has_seed: bool,
    /// `qemu.args` is exactly what this agent would write now.
    pub(crate) has_args: bool,
    /// The last generation that was started, from the record outside the VM's folder.
    pub(crate) started: Option<u64>,
    pub(crate) unit_active: bool,
    pub(crate) qmp_running: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Step {
    MakeDisk,
    MakeSeed,
    MakeArgs,
    Start,
    /// The unit is active for this generation but the record of it is not written yet: the agent
    /// stopped between `systemctl start` and the record, and writes it now instead of starting
    /// twice.
    RecordStarted,
}

impl Step {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Step::MakeDisk => "make disk",
            Step::MakeSeed => "make seed",
            Step::MakeArgs => "make arguments",
            Step::Start => "start",
            Step::RecordStarted => "record started",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Decision {
    pub(crate) steps: Vec<Step>,
    pub(crate) state: VmState,
    /// The generation that `state` is about.
    pub(crate) generation: u64,
}

pub(crate) fn decide(vm: &VmSpec, facts: &Facts) -> Decision {
    let generation = vm.generation;
    let was_started = facts.started.is_some_and(|started| started >= generation);
    let (steps, state) = match (facts.unit_active, was_started) {
        (true, _) => {
            let steps = if was_started {
                Vec::new()
            } else {
                vec![Step::RecordStarted]
            };
            (steps, state_of_active(facts))
        }
        (false, true) => (Vec::new(), VmState::Stopped),
        (false, false) => (steps_to_start(facts), VmState::Preparing),
    };
    Decision {
        steps,
        state,
        generation,
    }
}

/// Something is being made or started for it now, so what is there says nothing yet.
pub(crate) fn in_the_making(vm: &VmSpec) -> Decision {
    Decision {
        steps: Vec::new(),
        state: VmState::Preparing,
        generation: vm.generation,
    }
}

/// What is missing is made first, and the start follows at the next look.
fn steps_to_start(facts: &Facts) -> Vec<Step> {
    // Never a new disk for a VM that ran before: that would pass for its own, without its data. Without a
    // disk QEMU ends at once, and the VM is off.
    let needs_disk = !facts.has_disk && facts.started.is_none();
    let missing = [
        (needs_disk, Step::MakeDisk),
        (!facts.has_seed, Step::MakeSeed),
        (!facts.has_args, Step::MakeArgs),
    ];
    let missing: Vec<Step> = missing
        .into_iter()
        .filter_map(|(is_missing, step)| is_missing.then_some(step))
        .collect();
    if missing.is_empty() {
        vec![Step::Start]
    } else {
        missing
    }
}

fn state_of_active(facts: &Facts) -> VmState {
    if facts.qmp_running {
        VmState::Running
    } else {
        VmState::Preparing
    }
}

/// A VM that `atlasd` did not name: left alone, and reported only while its unit is active.
pub(crate) fn orphan(facts: &Facts) -> Option<Decision> {
    if !facts.unit_active {
        return None;
    }
    Some(Decision {
        steps: Vec::new(),
        state: state_of_active(facts),
        generation: facts.started.unwrap_or(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support;
    use crate::vm::validate;
    use agent_protocol::DesiredVm;

    fn vm(generation: u64) -> VmSpec {
        validate(&DesiredVm {
            generation,
            ..test_support::desired_vm()
        })
        .unwrap()
    }

    fn ready() -> Facts {
        Facts {
            has_disk: true,
            has_seed: true,
            has_args: true,
            ..Facts::default()
        }
    }

    #[test]
    fn a_new_vm_makes_disk_seed_and_arguments_but_does_not_start_yet() {
        let decision = decide(&vm(1), &Facts::default());
        assert_eq!(
            decision.steps,
            vec![Step::MakeDisk, Step::MakeSeed, Step::MakeArgs]
        );
        assert_eq!(decision.state, VmState::Preparing);
        assert_eq!(decision.generation, 1);
    }

    #[test]
    fn a_step_whose_result_is_there_is_skipped() {
        let mut facts = ready();
        facts.has_seed = false;
        let decision = decide(&vm(1), &facts);
        assert_eq!(decision.steps, vec![Step::MakeSeed]);
        facts.has_seed = true;
        facts.has_args = false;
        assert_eq!(decide(&vm(1), &facts).steps, vec![Step::MakeArgs]);
    }

    #[test]
    fn a_ready_vm_that_was_never_started_is_started() {
        let decision = decide(&vm(1), &ready());
        assert_eq!(decision.steps, vec![Step::Start]);
        assert_eq!(decision.state, VmState::Preparing);
    }

    #[test]
    fn the_same_generation_is_never_started_twice() {
        let mut facts = ready();
        facts.started = Some(1);
        let decision = decide(&vm(1), &facts);
        assert!(decision.steps.is_empty());
        assert_eq!(decision.state, VmState::Stopped);
        assert_eq!(decision.generation, 1);
    }

    #[test]
    fn a_larger_generation_is_started_when_the_unit_is_not_active() {
        let mut facts = ready();
        facts.started = Some(1);
        let decision = decide(&vm(2), &facts);
        assert_eq!(decision.steps, vec![Step::Start]);
        assert_eq!(decision.generation, 2);
    }

    #[test]
    fn an_older_generation_is_not_started_over_a_newer_one() {
        let mut facts = ready();
        facts.started = Some(3);
        let decision = decide(&vm(2), &facts);
        assert!(decision.steps.is_empty());
        assert_eq!(decision.state, VmState::Stopped);
    }

    #[test]
    fn running_needs_the_unit_and_qmp_together() {
        let mut facts = ready();
        facts.started = Some(1);
        facts.unit_active = true;
        facts.qmp_running = true;
        let decision = decide(&vm(1), &facts);
        assert_eq!(decision.state, VmState::Running);
        assert!(decision.steps.is_empty());
        facts.qmp_running = false;
        assert_eq!(decide(&vm(1), &facts).state, VmState::Preparing);
        // QMP cannot be answering for a unit that is not active; the claim is not trusted.
        facts.unit_active = false;
        facts.qmp_running = true;
        assert_eq!(decide(&vm(1), &facts).state, VmState::Stopped);
    }

    #[test]
    fn an_active_unit_without_the_record_gets_it_written_not_a_second_start() {
        let mut facts = ready();
        facts.unit_active = true;
        let decision = decide(&vm(1), &facts);
        assert_eq!(decision.steps, vec![Step::RecordStarted]);
        assert_eq!(decision.generation, 1);
        facts.started = Some(0);
        assert_eq!(decide(&vm(1), &facts).steps, vec![Step::RecordStarted]);
        facts.started = Some(1);
        assert!(decide(&vm(1), &facts).steps.is_empty());
    }

    #[test]
    fn an_active_unit_is_not_started_again_for_a_larger_generation() {
        let mut facts = ready();
        facts.started = Some(1);
        facts.unit_active = true;
        facts.qmp_running = true;
        let decision = decide(&vm(2), &facts);
        assert!(!decision.steps.contains(&Step::Start));
        assert_eq!(decision.state, VmState::Running);
    }

    #[test]
    fn nothing_is_made_for_a_vm_that_is_on_or_has_ended() {
        // QEMU can remove the files of its own folder.
        let mut facts = Facts {
            started: Some(1),
            unit_active: true,
            qmp_running: true,
            ..Facts::default()
        };
        assert!(decide(&vm(1), &facts).steps.is_empty());
        facts.unit_active = false;
        let decision = decide(&vm(1), &facts);
        assert!(decision.steps.is_empty());
        assert_eq!(decision.state, VmState::Stopped);
    }

    #[test]
    fn a_vm_that_ran_before_never_gets_a_new_disk() {
        let mut facts = ready();
        facts.has_disk = false;
        facts.started = Some(1);
        assert_eq!(decide(&vm(2), &facts).steps, vec![Step::Start]);
    }

    #[test]
    fn an_orphan_is_reported_only_while_active_and_never_touched() {
        let mut facts = Facts::default();
        assert!(orphan(&facts).is_none());
        facts.unit_active = true;
        let decision = orphan(&facts).unwrap();
        assert!(decision.steps.is_empty());
        assert_eq!(decision.state, VmState::Preparing);
        assert_eq!(decision.generation, 0);
        facts.qmp_running = true;
        facts.started = Some(4);
        let decision = orphan(&facts).unwrap();
        assert_eq!(decision.state, VmState::Running);
        assert_eq!(decision.generation, 4);
    }
}
