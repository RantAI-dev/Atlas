use std::collections::{BTreeMap, BTreeSet};

const FILES: [&str; 4] = ["mod.rs", "types.rs", "routes.rs", "tests.rs"];

pub(crate) struct Source {
    /// Its folder from the root of the repository, so that a message leads to the file.
    pub(crate) feature: String,
    /// The name in the feature's folder: `types.rs`, `types/disk.rs`.
    pub(crate) file: String,
    pub(crate) text: String,
}

impl Source {
    fn is_in(&self, part: &str) -> bool {
        self.file == format!("{part}.rs") || self.file.starts_with(&format!("{part}/"))
    }

    fn place(&self) -> String {
        format!("{}/{}", self.feature, self.file)
    }
}

pub(crate) fn missing_files(sources: &[Source]) -> Vec<String> {
    let features: BTreeSet<&str> = sources.iter().map(|one| one.feature.as_str()).collect();
    let mut problems = Vec::new();
    for feature in features {
        for file in FILES {
            let is_there = |one: &Source| one.feature == feature && one.file == file;
            if !sources.iter().any(is_there) {
                problems.push(format!("{feature}/{file} is missing. Copy the one of the example, crates/platform/tests/notes."));
            }
        }
    }
    problems
}

/// Something at a line that a feature does not do. `rule` is the name an exception uses.
struct Finding {
    line: usize,
    rule: &'static str,
    message: &'static str,
}

/// Words that a feature's code does not contain, and what to do instead.
const WORDS: [(&str, &str, &str); 5] = [
    (
        "json!(",
        "hand-json",
        "builds JSON by hand. Return a type from types.rs, so the web gets it too.",
    ),
    ("Deserialize<'de> for ", "own-parser", OWN_PARSER),
    ("deserialize_with", "own-parser", OWN_PARSER),
    (
        "built_in_project",
        "own-project",
        "chooses a project itself. Use caller.project, or it reaches records the caller may not see.",
    ),
    (
        "spawn(",
        "lost-work",
        "starts work that a restart of the server forgets. Store what has to be done, and let the part that looks after it do it.",
    ),
];
const OWN_PARSER: &str = "parses a field its own way. Use Nullable for a field that must be sent and may be null; add any other type to crates/platform with its tests.";

/// What this file does that a feature does not, and exceptions that nothing needs.
pub(crate) fn shape(source: &Source) -> Vec<String> {
    let place = source.place();
    let (findings, exceptions) = (findings(source), exceptions(source));
    let mut problems = Vec::new();
    for finding in &findings {
        if !exceptions.iter().any(|one| covers(*one, finding)) {
            let Finding {
                line,
                rule,
                message,
            } = finding;
            problems.push(format!("{place}:{line} {message} [{rule}]"));
        }
    }
    for (line, rule) in exceptions {
        if !findings.iter().any(|finding| covers((line, rule), finding)) {
            problems.push(format!("{place}:{line} allows `{rule}` and nothing under it needs that. Delete the exception."));
        }
    }
    problems
}

fn findings(source: &Source) -> Vec<Finding> {
    let mut found = Vec::new();
    if source.is_in("tests") {
        return found;
    }
    let text = &source.text;
    let mut add = |index: usize, rule, message| {
        let line = text[..index].matches('\n').count() + 1;
        found.push(Finding {
            line,
            rule,
            message,
        });
    };
    for (word, rule, message) in WORDS {
        for (index, _) in text.match_indices(word) {
            add(index, rule, message);
        }
    }
    for (index, _) in text.match_indices(".every::<") {
        if source.is_in("routes") {
            add(
                index,
                "every-project",
                "reads the records of all projects. Use state.store.list with caller.project.",
            );
        }
    }
    for (index, _) in text.match_indices("\nasync fn ") {
        let signature = text[index..].split("->").next().unwrap();
        if source.is_in("routes") && !signature.contains(": Caller") {
            add(
                index + 1,
                "caller",
                "is a handler that takes no Caller, so anybody can call it. Add `caller: Caller`.",
            );
        }
    }
    found
}

/// The exceptions of a file, `// shape-allow <rule>: <why>`, by line. guard-diff.sh sends a pull request
/// that adds one to the owner.
fn exceptions(source: &Source) -> Vec<(usize, &str)> {
    let lines = source.text.lines().enumerate();
    lines
        .filter_map(|(index, line)| {
            let (rule, why) = line.split_once("// shape-allow ")?.1.split_once(':')?;
            (why.trim().len() >= 10).then_some((index + 1, rule.trim()))
        })
        .collect()
}

/// An exception covers the two lines under it.
fn covers(exception: (usize, &str), finding: &Finding) -> bool {
    let (line, rule) = exception;
    rule == finding.rule && (line..=line + 2).contains(&finding.line)
}

pub(crate) fn copied_helpers(sources: &[Source]) -> Vec<String> {
    let mut places: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for source in sources.iter().filter(|source| !source.is_in("tests")) {
        for line in source.text.lines() {
            let private = line
                .trim_start_matches("pub(super) ")
                .trim_start_matches("pub(crate) ");
            let name = private
                .strip_prefix("fn ")
                .and_then(|rest| rest.split(['(', '<']).next());
            // Every feature has its own router.
            if let Some(name) = name.filter(|name| *name != "router") {
                places.entry(name).or_default().push(source.place());
            }
        }
    }
    let copies = places.iter().filter(|(_, places)| places.len() > 1);
    copies
        .map(|(name, places)| {
            let places = places.join(" and ");
            format!("`fn {name}` is in {places}. Keep one, in crates/platform, and import it.")
        })
        .collect()
}
