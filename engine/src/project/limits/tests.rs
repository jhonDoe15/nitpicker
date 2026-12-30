//! The cases that nitpicker's TypeScript answers too, for the languages whose limits it still judges.
use super::classes::{self, Class};
use super::depth::{self, Wording};
use super::files::{self, File};
use super::functions::{self, Advice, Function};
use super::{Filled, fill, followed_by};
use crate::project::exceptions::Exceptions;
use crate::project::rows::Row;
use serde_json::Value;
use std::collections::HashMap;

const CASES: &str = include_str!("../../../../shared/limits/fixtures/limit-cases.json");

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn text(value: &Value) -> &str {
    value.as_str().expect("a text")
}

fn number(value: &Value) -> usize {
    value.as_u64().expect("a number") as usize
}

fn exceptions(case: &Value) -> Exceptions {
    Exceptions::read(&case["exceptions"]).expect("exceptions")
}

fn files(case: &Value) -> Vec<File<'_>> {
    (list(&case["files"]).iter())
        .map(|file| File {
            path: text(&file["path"]),
            is_test: file["kind"] == "test",
        })
        .collect()
}

/// Compares what each case of a kind gives with what is written for it.
fn check(kind: &str, found: impl Fn(&Value) -> Vec<Row>) {
    let cases: Value = serde_json::from_str(CASES).expect("the cases");
    assert!(!list(&cases[kind]).is_empty(), "no cases of {kind}");
    for case in list(&cases[kind]) {
        let mut rows = found(case);
        rows.iter_mut().for_each(|row| row.tool = "structure".to_string());
        let rows = serde_json::to_value(rows).expect("json");
        assert_eq!(rows, case["findings"], "{kind}: {}", case["name"]);
    }
}

#[test]
fn limits_functions() {
    check("functions", |case| {
        let functions = list(&case["functions"]).iter().map(|entry| Function {
            name: text(&entry["name"]),
            start: number(&entry["start"]),
            end: number(&entry["end"]),
            lines: number(&entry["lines"]),
            statements: number(&entry["statements"]),
            max_control_nesting: number(&entry["maxControlNesting"]),
            parameters: number(&entry["parameters"]),
            has_fixed_parameters: entry["override"] == true,
        });
        let functions: Vec<Function> = functions.collect();
        let advice = Advice {
            lines: case["hints"]["lines"].as_str(),
            split: None,
        };
        functions::rows(text(&case["path"]), text(&case["text"]), &functions, (advice, true))
    });
}

#[test]
fn limits_files_and_their_folders() {
    check("files", |case| {
        let texts: HashMap<&str, &str> = (list(&case["files"]).iter())
            .map(|file| (text(&file["path"]), text(&file["text"])))
            .collect();
        files::rows(
            &files(case),
            |path| Ok(texts[path]),
            (&case["thresholds"], &exceptions(case)),
        )
        .expect("rows")
    });
}

#[test]
fn limits_classes() {
    check("classes", |case| {
        let classes = list(&case["classes"]).iter().map(|entry| Class {
            path: text(&entry["file"]),
            name: text(&entry["name"]),
            line: number(&entry["start"]),
            methods: number(&entry["methods"]),
            fields: number(&entry["fields"]),
            inheritance_depth: number(&entry["inheritanceDepth"]),
        });
        classes::rows(&classes.collect::<Vec<_>>(), &case["thresholds"], &exceptions(case))
    });
}

#[test]
fn limits_how_deep_folders_go() {
    check("folders", |case| {
        let wording = Wording {
            subject: text(&case["wording"]["subject"]),
            below: text(&case["wording"]["below"]),
            advice: text(&case["wording"]["advice"]),
        };
        let below = |path: &str| {
            let folder = path.rsplit_once('/')?.0;
            folder.strip_prefix("src/").map(|rest| rest.split('/').count())
        };
        let limit = number(&case["limit"]);
        depth::rows(&files(case), (limit, &wording), &exceptions(case), below)
    });
}

#[test]
fn says_what_to_mind_when_code_moves_out_of_a_function() {
    let long = Function {
        name: "run",
        start: 1,
        end: 1,
        lines: 51,
        statements: 1,
        max_control_nesting: 3,
        parameters: 0,
        has_fixed_parameters: false,
    };
    let advice = Advice {
        lines: Some("Keep a table whole."),
        split: Some("Mind the names."),
    };
    let rows = functions::rows("a.ts", "run", &[long], (advice, false));
    let said: Vec<_> = (rows.iter())
        .map(|row| (row.message.contains("Mind the names."), row.allowed_form.as_deref()))
        .collect();
    let nesting = "Return early instead of nesting; where the deepest level already does, move the inner loop or \
                   callback into a named function, or flatten the lists first.";
    assert_eq!(said, [(true, Some("Keep a table whole.")), (false, Some(nesting))]);
}

#[test]
fn fills_a_text_and_keeps_its_way_out() {
    let filled = fill(
        "{name} has {value} {metric}. ⟦Split {name}.⟧ Or ⟦leave it.⟧",
        &[("name", "run"), ("value", "9")],
    );
    let expected = Filled {
        message: "run has 9 undefined. Split run. Or leave it.".to_string(),
        form: Some("Split run. leave it.".to_string()),
    };
    assert_eq!(filled, expected);
    assert_eq!(fill("a⟧ b", &[]).form, None);
    assert_eq!(
        ["a", "a."].map(|text| followed_by(text, Some("B."))),
        ["a. B.", "a. B."]
    );
}
