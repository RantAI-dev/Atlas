//! Which crate may use which. A new row, or a new name in a row, is the owner's decision.

#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "test code outside a #[test] function"
)]

use std::process::Command;

use serde_json::Value;

const ALLOWED: &[(&str, &[&str])] = &[
    ("platform", &[]),
    ("agent-protocol", &[]),
    ("logs", &[]),
    ("features", &["agent-protocol", "platform"]),
    ("atlasd", &["features", "logs", "platform"]),
    // It runs as another account on every server, so it has nothing that can reach the store.
    ("agent", &["agent-protocol", "logs"]),
    ("architecture", &[]),
];

/// Crates with lints of their own. The workspace forbids `unsafe`, and no `#[allow]` lifts that. Code
/// that cannot do without it goes in a small crate of its own, and the owner adds its name here.
const OWN_LINTS: &[&str] = &[];

/// Libraries that only one crate may use, so there is one place that knows how to talk to what is behind it.
const ONLY_IN: &[(&str, &str, &str)] = &[
    (
        "etcd-client",
        "platform",
        "Use state.store. If it lacks something, add it there with a test.",
    ),
    (
        "argon2",
        "platform",
        "Passwords of Atlas accounts are checked there, and nowhere else.",
    ),
];

fn packages() -> Vec<Value> {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .output()
        .unwrap();
    let metadata: Value = serde_json::from_slice(&output.stdout).unwrap();
    metadata["packages"].as_array().unwrap().clone()
}

#[test]
fn every_crate_has_the_lints_of_the_workspace() {
    let mut problems = Vec::new();
    for package in packages() {
        let name = package["name"].as_str().unwrap();
        let manifest = std::fs::read_to_string(package["manifest_path"].as_str().unwrap()).unwrap();
        if !OWN_LINTS.contains(&name) && !manifest.contains("[lints]\nworkspace = true") {
            problems.push(format!("{name} has no lints, so unsafe and unwrap pass in it. Add `[lints]` and `workspace = true` to its Cargo.toml."));
        }
    }
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
}

#[test]
fn crates_depend_only_downwards() {
    let packages = packages();
    let names: Vec<&str> = packages.iter().filter_map(|p| p["name"].as_str()).collect();

    let mut problems = Vec::new();
    for package in &packages {
        let name = package["name"].as_str().unwrap();
        let Some((_, allowed)) = ALLOWED.iter().find(|(row, _)| *row == name) else {
            problems.push(format!(
                "{name} is not in ALLOWED. A feature is a folder in crates/features, not a crate."
            ));
            continue;
        };
        for dependency in package["dependencies"].as_array().unwrap() {
            let used = dependency["name"].as_str().unwrap();
            let is_dev = dependency["kind"] == "dev";
            if names.contains(&used) && !is_dev && !allowed.contains(&used) {
                problems.push(format!(
                    "{name} uses {used}. Move the shared code down into platform."
                ));
            }
        }
    }
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
}

#[test]
fn a_library_with_one_owner_is_used_there_only() {
    let mut problems = Vec::new();
    for package in packages() {
        let name = package["name"].as_str().unwrap();
        for dependency in package["dependencies"].as_array().unwrap() {
            let used = dependency["name"].as_str().unwrap();
            for (library, owner, instead) in ONLY_IN {
                if used == *library && name != *owner {
                    problems.push(format!(
                        "{name} uses {library}, which belongs to {owner}. {instead}"
                    ));
                }
            }
        }
    }
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
}
