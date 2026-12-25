use crate::solver::questions::{options_of, term_of};
use crate::solver::replay::{corpus_files, recorded_files};
use crate::solver::{Counterexample, counterexample};
use crate::typescript::rules::logic_terms::Term;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

fn labels(text: &str) -> BTreeSet<&str> {
    text.split(", ")
        .filter(|part| !part.is_empty())
        .map(|part| part.rsplit_once(" = ").map_or(part, |(label, _)| label))
        .collect()
}

/// A name whose number the question never reads is shown only when it is NaN, so the engine may name fewer of those.
fn without_not_a_number(text: &str) -> String {
    text.split(", ")
        .filter(|part| !part.ends_with(" = NaN"))
        .collect::<Vec<&str>>()
        .join(", ")
}

fn compared(expected: &str, found: &Counterexample) -> Result<&'static str, String> {
    match (expected, found) {
        ("none", Counterexample::Impossible) => Ok("none"),
        ("none", Counterexample::Unsettled) => Ok("none, engine unsettled"),
        ("none", Counterexample::Found(text)) => Err(format!("z3 found none, engine {text}")),
        (_, Counterexample::Impossible) => Err(format!("z3 found {expected}, engine proves there is none")),
        (_, Counterexample::Unsettled) => Err(format!("z3 found {expected}, engine unsettled")),
        (_, Counterexample::Found(text)) if text == expected => Ok("same values"),
        (_, Counterexample::Found(text)) if labels(text) == labels(expected) => Ok("same names, other values"),
        (_, Counterexample::Found(text)) if labels(text).is_superset(&labels(expected)) => {
            Ok("names z3 left unset too")
        }
        (_, Counterexample::Found(text)) if labels(text).is_superset(&labels(&without_not_a_number(expected))) => {
            Ok("a name z3 made not a number is left out")
        }
        (_, Counterexample::Found(text)) => Err(format!("z3 named {expected}, engine {text}")),
    }
}

#[test]
fn recorded_counterexamples_name_what_z3_names() {
    let mut differences = Vec::new();
    let mut tally: BTreeMap<&str, usize> = BTreeMap::new();
    let mut models = std::env::var("NITPICKER_SOLVER_MODELS")
        .ok()
        .map(|path| std::fs::File::create(path).expect("models file opens"));
    let recorded = recorded_files();
    for file in corpus_files() {
        let text = std::fs::read_to_string(&file).expect("corpus file reads");
        for (number, line) in text.lines().enumerate() {
            let row: Value = serde_json::from_str(line).expect("corpus line parses");
            if row["explain"] != Value::Bool(true) {
                continue;
            }
            let conditions: Vec<Term> = row["conditions"]
                .as_array()
                .map(|all| all.iter().map(term_of).collect())
                .unwrap_or_default();
            let found = counterexample(&conditions, &term_of(&row["query"]), options_of(&row));
            let expected = row["z3"].as_str().unwrap_or("none");
            if recorded.contains(&file) && found == Counterexample::Unsettled {
                differences.push(format!(
                    "{}:{} is a recorded question left unsettled",
                    file.display(),
                    number + 1
                ));
            }
            match compared(expected, &found) {
                Ok(kind) => *tally.entry(kind).or_default() += 1,
                Err(difference) => differences.push(format!("{}:{} {difference}", file.display(), number + 1)),
            }
            if let (Some(out), Counterexample::Found(text)) = (models.as_mut(), &found) {
                let (conditions, query, options) = (&row["conditions"], &row["query"], &row["options"]);
                let checked = json!({ "conditions": conditions, "query": query, "options": options, "engine": text });
                writeln!(out, "{checked}").expect("models file writes");
            }
        }
    }
    eprintln!("{tally:#?}");
    assert!(
        differences.is_empty(),
        "{} differences:\n{}",
        differences.len(),
        differences.join("\n")
    );
}
