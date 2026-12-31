//! The cases that nitpicker's TypeScript answers too, for the languages whose definitions it still judges.
use super::collisions::name_collisions;
use super::copies::duplicate_definitions;
use super::siblings::{Before, edited_siblings};
use super::{Context, Definition, Listed, mark_roles, mark_used, sources, unique};
use crate::project::exceptions::Exceptions;
use crate::project::rows::Row;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

const CASES: &str = include_str!("../../../../shared/rules/facts/fixtures/reuse-cases.json");

fn read<T: DeserializeOwned>(value: &Value) -> T {
    serde_json::from_value(value.clone()).expect("facts")
}

/// The definitions, each with the words of its code as its tokens.
fn definitions(written: &Value) -> Value {
    let tokens = |code: &Value| -> Option<Value> { Some(json!(code.as_str()?.split_whitespace().collect::<Vec<_>>())) };
    let mut definitions = written.as_array().expect("definitions").clone();
    for definition in &mut definitions {
        let (whole, untyped) = (tokens(&definition["code"]), tokens(&definition["untypedCode"]));
        definition["tokens"] = whole.expect("code");
        definition["untypedTokens"] = json!(untyped);
    }
    json!(definitions)
}

fn before(case: &Value, file: &str) -> Before {
    let mut listed: Vec<Listed> = read(&definitions(&case["before"]));
    listed.retain(|definition| definition.file == file);
    let definitions: Vec<Definition> = listed.into_iter().map(|listed| listed.definition).collect();
    Before {
        is_unchanged: false,
        definitions,
    }
}

fn found(case: &Value) -> Vec<Row> {
    let facts = &case["facts"];
    let (modules, packages): (Vec<_>, Vec<_>) = (read(&facts["modules"]), read(&facts["packages"]));
    let mut sources = sources(read(&definitions(&facts["definitions"])), &modules, &packages);
    let mut imports: Vec<_> = read(&facts["imports"]);
    mark_roles(&mut imports, &modules);
    mark_used(&mut sources, &imports);
    let exceptions = Exceptions::read(&case["exceptions"]).expect("exceptions");
    let context = Context {
        exceptions: &exceptions,
        duplicates_across_packages: case["duplicatesAcrossPackages"] == true,
        siblings_across_packages: case["siblingCopiesAcrossPackages"] == true,
    };
    unique(match case["rule"].as_str() {
        Some("duplicate-definition") => duplicate_definitions(&sources, &context, case["privateCopyFix"].as_str()),
        Some("exported-name-collision") => name_collisions(&sources, &imports, &context, |_| {
            case["collisionFix"].as_str().map(String::from)
        }),
        Some("sibling-copy-edit") => edited_siblings(&sources, &context, |file| before(case, file)),
        rule => panic!("no rule {rule:?}"),
    })
}

#[test]
fn finds_what_the_typescript_finds() {
    let cases: Value = serde_json::from_str(CASES).expect("the cases");
    for case in cases["cases"].as_array().expect("cases") {
        let mut rows = found(case);
        rows.iter_mut().for_each(|row| row.tool = "structure".to_string());
        let rows = serde_json::to_value(rows).expect("json");
        assert_eq!(rows, case["findings"], "{}: {}", case["rule"], case["name"]);
    }
}
