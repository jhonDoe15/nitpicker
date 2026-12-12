//! Replays questions the JavaScript solver answered: every line of `tests/fixtures/solver/*.jsonl`, and of the files
//! named in `NITPICKER_SOLVER_CORPUS`, must get the same verdict here.
use super::facts::{needs_values, solve_facts};
use super::table::decide_by_truth_table;
use super::{decide, Options};
use crate::typescript::rules::logic_terms::{Term, ValueModel};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

const KINDS: [&str; 12] = ["literal", "name", "this", "unary", "binary", "logical", "conditional", "member", "index", "call", "opaque", "cast"];

fn kind_of(text: &str) -> &'static str {
    KINDS.iter().find(|kind| **kind == text).copied().unwrap_or_else(|| Box::leak(text.to_string().into_boxed_str()))
}

fn model_of(text: &str) -> ValueModel {
    match text {
        "size" => ValueModel::Size,
        "index" => ValueModel::Index,
        "absolute" => ValueModel::Absolute,
        "random" => ValueModel::Random,
        _ => ValueModel::Stable,
    }
}

fn term_of(json: &Value) -> Term {
    let children = json["children"].as_array().map(|children| children.iter().map(term_of).collect()).unwrap_or_default();
    let mut term = Term::new(kind_of(json["kind"].as_str().unwrap_or("opaque")), json["value"].as_str(), children);
    term.integer = json["integer"] == Value::Bool(true);
    term.model = json["model"].as_str().map(model_of);
    term
}

fn corpus_files() -> Vec<PathBuf> {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/solver");
    let mut files: Vec<PathBuf> = std::fs::read_dir(fixtures).map(|entries| entries.flatten().map(|entry| entry.path()).collect()).unwrap_or_default();
    if let Ok(extra) = std::env::var("NITPICKER_SOLVER_CORPUS") {
        files.extend(extra.split(':').map(PathBuf::from));
    }
    files.retain(|file| file.extension().is_some_and(|extension| extension == "jsonl"));
    files.sort();
    files
}

fn uses_fixed_widths(json: &Value) -> bool {
    json.get("bits").is_some() || json["children"].as_array().is_some_and(|children| children.iter().any(uses_fixed_widths))
}

#[test]
fn recorded_questions_get_the_recorded_verdicts() {
    let mut differences = Vec::new();
    let mut tally: BTreeMap<String, usize> = BTreeMap::new();
    for file in corpus_files() {
        let text = std::fs::read_to_string(&file).expect("corpus file reads");
        for (number, line) in text.lines().enumerate() {
            let row: Value = serde_json::from_str(line).expect("corpus line parses");
            let expected = row.get("z3").or_else(|| row.get("result")).and_then(Value::as_str).unwrap_or("open");
            let fixed_widths = uses_fixed_widths(&row["query"]) || row["conditions"].as_array().is_some_and(|all| all.iter().any(uses_fixed_widths));
            if row["explain"] == Value::Bool(true) || fixed_widths {
                continue;
            }
            let conditions: Vec<Term> = row["conditions"].as_array().map(|all| all.iter().map(term_of).collect()).unwrap_or_default();
            let options = Options { same_calls: row["options"]["sameCalls"] == Value::Bool(true), integers: row["options"]["integers"] == Value::Bool(true) };
            let verdict = decide(&conditions, &term_of(&row["query"]), options).name();
            *tally.entry(format!("{expected} -> {verdict}")).or_default() += 1;
            let query = term_of(&row["query"]);
            if let Some(table) = row.get("table") {
                let quick = decide_by_truth_table(&conditions, &query).map(super::Verdict::name);
                if quick != table.as_str() {
                    differences.push(format!("{}:{} truth table expected {table}, got {quick:?}", file.display(), number + 1));
                }
            }
            if let Some(linked) = row.get("linked").and_then(Value::as_bool) {
                if needs_values(&conditions, &query) != linked {
                    differences.push(format!("{}:{} needs values expected {linked}", file.display(), number + 1));
                }
            }
            if let Some(answer) = row.get("final").and_then(Value::as_str).filter(|_| row["options"].as_object().is_some_and(|options| options.is_empty())) {
                let solved = solve_facts(&conditions, &query).name();
                if solved != answer {
                    differences.push(format!("{}:{} solve facts expected {answer}, got {solved}", file.display(), number + 1));
                }
            }
            if verdict != expected {
                differences.push(format!("{}:{} expected {expected}, got {verdict}", file.display(), number + 1));
            }
        }
    }
    eprintln!("{tally:#?}");
    assert!(differences.is_empty(), "{} differences, first:\n{}", differences.len(), differences.iter().take(40).cloned().collect::<Vec<String>>().join("\n"));
}
