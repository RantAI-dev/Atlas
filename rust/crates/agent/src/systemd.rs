//! Talks to systemd: which VM units are active, and starting one. Always as a process with
//! arguments, never through a shell.

use std::collections::HashSet;
use std::time::Duration;

use tokio::process::Command;
use uuid::Uuid;

use crate::Programs;
use crate::short_id::{from_short_id, short_id};

const PATIENCE: Duration = Duration::from_secs(10);

pub(crate) fn unit_name(id: Uuid) -> String {
    format!("atlas-vm@{}.service", short_id(id))
}

/// Runs a program and gives back what it said on stdout. On failure the error carries what the
/// program said on stderr (trimmed), for the log of the step that failed. The child is killed
/// if the caller goes away, so a `qemu-img` being run for a disk ends with the agent.
pub(crate) async fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|error| format!("{program}: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        return Ok(stdout);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stderr = stderr.trim();
    let said = if stderr.is_empty() {
        "no output"
    } else {
        stderr
    };
    Err(format!(
        "{} {} failed: {}",
        program,
        args.join(" "),
        truncate(said)
    ))
}

fn truncate(text: &str) -> String {
    const MAX: usize = 500;
    if text.len() <= MAX {
        return text.to_owned();
    }
    let mut end = MAX;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

/// The ids of the VM units that systemd says are on, from one `show` for all `atlas-vm@*.service`.
/// One that is only starting or stopping has a process too. One that ended is not listed.
pub(crate) async fn active(programs: &Programs) -> Result<HashSet<Uuid>, String> {
    let arguments = ["show", "--property=Id,ActiveState", "atlas-vm@*.service"];
    let shown = ask(programs, &arguments).await?;
    Ok(parse_active(&shown))
}

/// A systemd that does not answer is a failure like any other: it is logged, and tried again.
async fn ask(programs: &Programs, arguments: &[&str]) -> Result<String, String> {
    let answer = run(&programs.systemctl, arguments);
    let answer = tokio::time::timeout(PATIENCE, answer).await;
    answer.map_err(|error| format!("systemctl: {error}"))?
}

pub(crate) fn parse_active(shown: &str) -> HashSet<Uuid> {
    let mut active = HashSet::new();
    let mut current: Option<Uuid> = None;
    for line in shown.lines() {
        if let Some(unit) = line.strip_prefix("Id=") {
            current = unit_id(unit);
        } else if let Some(state) = line.strip_prefix("ActiveState=")
            && !matches!(state, "inactive" | "failed")
            && let Some(id) = current
        {
            active.insert(id);
        }
    }
    active
}

fn unit_id(unit: &str) -> Option<Uuid> {
    from_short_id(unit.strip_prefix("atlas-vm@")?.strip_suffix(".service")?)
}

pub(crate) async fn start(programs: &Programs, id: Uuid) -> Result<(), String> {
    // When the VM was started all the same, the next look finds it on.
    let arguments = ["start", "--no-ask-password", &unit_name(id)];
    ask(programs, &arguments).await.map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support;

    const ID: &str = "0h248h248h248h248h248h248h";
    const OTHER: &str = "1248h248h248h248h248h248h2";

    #[test]
    fn only_active_vm_units_are_active() {
        let shown = format!(
            "Id=atlas-vm@{ID}.service\nActiveState=STATE\n\n\
             Id=atlas-vm@{OTHER}.service\nActiveState=inactive\n\n\
             Id=other.service\nActiveState=active\n"
        );
        let on = |state: &str| parse_active(&shown.replace("STATE", state));
        let one = HashSet::from([from_short_id(ID).unwrap()]);
        for state in ["active", "activating", "deactivating"] {
            assert_eq!(on(state), one, "{state}");
        }
        assert!(on("failed").is_empty());
    }

    #[test]
    fn an_ended_unit_absent_from_the_listing_is_not_active() {
        assert!(parse_active("").is_empty());
        assert!(parse_active("ActiveState=active\n").is_empty());
    }

    #[tokio::test]
    async fn start_calls_systemctl_with_the_unit_as_one_argument() {
        let dir = test_support::TempDir::new("systemd");
        let log = dir.path().join("calls.log");
        let script = test_support::write_script(
            dir.path(),
            "systemctl",
            &format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n", log.display()),
        );
        let programs = Programs {
            systemctl: script.to_string_lossy().into_owned(),
            ..Programs::default()
        };
        start(&programs, from_short_id(ID).unwrap()).await.unwrap();
        let calls = std::fs::read_to_string(&log).unwrap();
        assert_eq!(
            calls,
            format!("start\n--no-ask-password\natlas-vm@{ID}.service\n")
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_systemd_that_does_not_answer_is_not_waited_for_for_ever() {
        let dir = test_support::TempDir::new("systemd-hangs");
        let script = test_support::write_script(dir.path(), "systemctl", "#!/bin/sh\nsleep 600\n");
        let programs = Programs {
            systemctl: script.to_string_lossy().into_owned(),
            ..Programs::default()
        };
        assert!(start(&programs, from_short_id(ID).unwrap()).await.is_err());
        assert!(active(&programs).await.is_err());
    }

    #[tokio::test]
    async fn a_failing_program_says_what_it_said() {
        let dir = test_support::TempDir::new("systemd-fail");
        let script = test_support::write_script(
            dir.path(),
            "bad",
            "#!/bin/sh\necho something broke >&2\nexit 3\n",
        );
        let error = run(script.to_string_lossy().as_ref(), &["start"])
            .await
            .unwrap_err();
        assert!(error.contains("something broke"), "{error}");
    }
}
