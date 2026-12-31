//! What every feature folder looks like. Each message says how to fix what it found.

#![allow(clippy::unwrap_used, reason = "test code outside a #[test] function")]

mod rules;

use std::fs;
use std::path::{Path, PathBuf};

use rules::{Source, copied_helpers, missing_files, shape};

/// Read when the test runs, not when it is built: checkouts may share one build folder.
fn crates() -> PathBuf {
    let crate_folder = std::env::var_os("CARGO_MANIFEST_DIR").unwrap();
    Path::new(&crate_folder).join("..")
}

/// Every feature, and the example they copy, which has to keep to the same rules.
fn sources() -> Vec<Source> {
    let mut folders = vec![crates().join("platform/tests/notes")];
    for entry in fs::read_dir(crates().join("features/src")).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            folders.push(path);
        }
    }
    folders
        .iter()
        .flat_map(|folder| sources_in(folder))
        .collect()
}

fn sources_in(folder: &Path) -> Vec<Source> {
    let mut found = Vec::new();
    let mut waiting = vec![folder.to_owned()];
    while let Some(path) = waiting.pop() {
        if path.is_dir() {
            let entries = fs::read_dir(&path).unwrap();
            waiting.extend(entries.map(|entry| entry.unwrap().path()));
            continue;
        }
        found.push(Source {
            feature: format!(
                "rust/crates/{}",
                folder.strip_prefix(crates()).unwrap().display()
            ),
            file: path.strip_prefix(folder).unwrap().display().to_string(),
            text: fs::read_to_string(&path).unwrap(),
        });
    }
    found
}

fn report(problems: &[String]) {
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
}

#[test]
fn a_feature_has_the_same_files_as_the_example() {
    report(&missing_files(&sources()));
}

#[test]
fn a_feature_is_in_the_list() {
    let list = fs::read_to_string(crates().join("features/src/lib.rs")).unwrap();
    let mut problems = Vec::new();
    for entry in fs::read_dir(crates().join("features/src")).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().display().to_string();
        if path.is_dir() && !list.contains(&format!("merge({name}::router())")) {
            problems.push(format!("features/{name} is in no list, so nobody can call it. Add .merge({name}::router()) in features/src/lib.rs."));
        }
    }
    report(&problems);
}

#[test]
fn a_feature_keeps_to_the_shape() {
    let sources = sources();
    report(&sources.iter().flat_map(shape).collect::<Vec<_>>());
}

#[test]
fn a_helper_is_written_once() {
    report(&copied_helpers(&sources()));
}

/// Wrong code on purpose: each rule must find its own mistake, or it guards nothing.
#[test]
fn every_rule_finds_what_it_is_for() {
    for (text, rule) in [
        (
            "\nasync fn list(state: State<AppState>) -> ApiResult<()> {}",
            "caller",
        ),
        ("\n    let answer = json!({\"a\": 1});", "hand-json"),
        ("\n    #[serde(deserialize_with = \"day\")]", "own-parser"),
        (
            "\n    let project = built_in_project(&state).await?;",
            "own-project",
        ),
        (
            "\n    let all = store.every::<Vm>().await?;",
            "every-project",
        ),
        ("\n    tokio::spawn(start(vm));", "lost-work"),
        ("\n    tokio::task::spawn(start(vm));", "lost-work"),
        (
            "\n    // shape-allow caller: this one is not needed\n",
            "nothing under it needs",
        ),
    ] {
        let problems = shape(&source("routes.rs", text));
        let found = matches!(problems.as_slice(), [one] if one.contains(rule));
        assert!(found, "{rule}: {problems:?}");
    }
}

#[test]
fn an_exception_with_a_reason_is_accepted() {
    let text = "\n// shape-allow lost-work: only warms a cache\ntokio::spawn(warm());";
    assert_eq!(shape(&source("routes.rs", text)), Vec::<String>::new());
    let no_reason = "\n// shape-allow lost-work: ok\ntokio::spawn(warm());";
    assert_eq!(shape(&source("routes.rs", no_reason)).len(), 1);
}

#[test]
fn a_missing_file_and_a_copied_helper_are_found() {
    let sources = [
        source("mod.rs", ""),
        source("routes.rs", "\nfn gib(bytes: u64) -> u64 {}"),
        source("types.rs", "\npub(super) fn gib(bytes: u64) -> u64 {}"),
    ];
    assert_eq!(missing_files(&sources).len(), 1);
    assert_eq!(copied_helpers(&sources).len(), 1);
}

fn source(file: &str, text: &str) -> Source {
    Source {
        feature: "planted".to_owned(),
        file: file.to_owned(),
        text: text.to_owned(),
    }
}
