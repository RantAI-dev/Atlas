//! Talks to systemd: which VM units are active, and starting one. Always as a process with
//! arguments, never through a shell.

use std::collections::HashSet;
use std::time::Duration;

use tokio::process::Command;
use uuid::Uuid;

use crate::Programs;

const PATIENCE: Duration = Duration::from_secs(10);

pub(crate) fn unit_name(id: Uuid) -> String {
    format!("atlas-vm@{id}.service")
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
    let shown = run(&programs.systemctl, &arguments);
    let shown = tokio::time::timeout(PATIENCE, shown).await;
    let shown = shown.map_err(|error| format!("systemctl: {error}"))??;
    Ok(parse_active(&shown))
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
    let id = unit.strip_prefix("atlas-vm@")?.strip_suffix(".service")?;
    Uuid::parse_str(id).ok()
}

pub(crate) async fn start(programs: &Programs, id: Uuid) -> Result<(), String> {
    run(
        &programs.systemctl,
        &["start", "--no-ask-password", &unit_name(id)],
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support;

    const ID: &str = "11111111-1111-1111-1111-111111111111";
    const OTHER: &str = "22222222-2222-2222-2222-222222222222";

    #[test]
    fn only_active_vm_units_are_active() {
        let shown = format!(
            "Id=atlas-vm@{ID}.service\nActiveState=STATE\n\n\
             Id=atlas-vm@{OTHER}.service\nActiveState=inactive\n\n\
             Id=other.service\nActiveState=active\n"
        );
        let on = |state: &str| parse_active(&shown.replace("STATE", state));
        let one = HashSet::from([Uuid::parse_str(ID).unwrap()]);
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
        start(&programs, Uuid::parse_str(ID).unwrap())
            .await
            .unwrap();
        let calls = std::fs::read_to_string(&log).unwrap();
        assert_eq!(
            calls,
            format!("start\n--no-ask-password\natlas-vm@{ID}.service\n")
        );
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
