//! Decides, purely, what a VM needs and what state it is in. No files, no processes: `main.rs`
//! gathers the facts and carries the decision out.
//!
//! The rules: a step whose result is there is skipped; the same generation is never started
//! twice, and a larger one is started when the unit is not active; nothing is stopped here.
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
    /// The generation to report: the last one started, or the one being prepared.
    pub(crate) generation: u64,
}

pub(crate) fn decide(vm: &VmSpec, facts: &Facts) -> Decision {
    let generation = vm.generation;
    let mut steps = Vec::new();
    if !facts.has_disk {
        steps.push(Step::MakeDisk);
    }
    if !facts.has_seed {
        steps.push(Step::MakeSeed);
    }
    if !facts.has_args {
        steps.push(Step::MakeArgs);
    }
    let files_ready = steps.is_empty();
    let started_for_gen = facts.started == Some(generation);
    if facts.unit_active {
        let not_recorded = facts.started.is_none_or(|started| started < generation);
        if not_recorded && !started_for_gen {
            steps.push(Step::RecordStarted);
        }
    } else if files_ready && facts.started.is_none_or(|started| started < generation) {
        steps.push(Step::Start);
    }
    let state = if facts.unit_active && facts.qmp_running {
        VmState::Running
    } else if !facts.unit_active && started_for_gen && files_ready {
        VmState::Stopped
    } else {
        VmState::Preparing
    };
    let reported = if facts.unit_active && !steps.contains(&Step::RecordStarted) {
        facts
            .started
            .filter(|started| *started <= generation)
            .unwrap_or(generation)
    } else {
        generation
    };
    Decision {
        steps,
        state,
        generation: reported,
    }
}

/// A VM that `atlasd` did not name: left alone, and reported only while its unit is active.
pub(crate) fn orphan(facts: &Facts) -> Option<Decision> {
    if !facts.unit_active {
        return None;
    }
    Some(Decision {
        steps: Vec::new(),
        state: if facts.qmp_running {
            VmState::Running
        } else {
            VmState::Preparing
        },
        generation: facts.started.unwrap_or(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::validate;
    use agent_protocol::DesiredVm;

    fn vm(generation: u64) -> VmSpec {
        validate(&DesiredVm {
            id: "11111111-1111-1111-1111-111111111111".to_owned(),
            generation,
            name: "vm-one".to_owned(),
            cpus: 1,
            memory_mib: 512,
            disk_gib: 1,
            image_id: "22222222-2222-2222-2222-222222222222".to_owned(),
            user_name: "raka".to_owned(),
            password_hash: "$6$salt$hash".to_owned(),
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
        assert!(!decision.steps.contains(&Step::Start));
        assert_eq!(decision.state, VmState::Preparing);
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
    fn making_a_disk_while_qmp_says_running_reports_preparing_or_running() {
        // The files are remade by renaming over them; QEMU keeps the opened ones. The state
        // still follows QMP.
        let mut facts = ready();
        facts.has_disk = false;
        facts.started = Some(1);
        facts.unit_active = true;
        facts.qmp_running = true;
        let decision = decide(&vm(1), &facts);
        assert_eq!(decision.steps, vec![Step::MakeDisk]);
        assert_eq!(decision.state, VmState::Running);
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
