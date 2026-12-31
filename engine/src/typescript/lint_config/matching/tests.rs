use super::{Matching, Scope};
use serde::Deserialize;

/// A config, and for each path the entries `@eslint/config-array` merges for it, or nothing for a path it leaves out.
#[derive(Deserialize)]
struct Case {
    entries: Vec<Scope>,
    rows: Vec<(String, Option<Vec<usize>>)>,
}

#[test]
fn picks_the_entries_eslint_picks() {
    let given = std::env::var("NITPICKER_CONFIG_CASES").map(|path| std::fs::read_to_string(path).expect("cases"));
    let cases = given.as_deref().unwrap_or(include_str!("cases.jsonl"));
    let mut wrong = Vec::new();
    for (line, case) in cases.lines().enumerate() {
        let case: Case = serde_json::from_str(case).expect("a case");
        let mut matching = Matching::new(case.entries.iter()).expect("globs");
        for (path, expected) in case.rows {
            let picked = matching.entries_of(&path).expect("an answer");
            if picked != expected {
                wrong.push(format!("config {line} on {path}: {picked:?}, not {expected:?}"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong, such as\n{}",
        wrong.len(),
        wrong[..wrong.len().min(30)].join("\n")
    );
}
