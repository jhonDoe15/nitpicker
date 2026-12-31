//! `CopiedConstantInTest`: a literal of a test that repeats the value of a constant the test can name.
mod constants;
mod literals;
mod scopes;
mod sight;
#[cfg(test)]
mod tests;
mod values;

use super::{Row, row};
use crate::java::members::{Layout, read_header};
use crate::java::tokens::tokenize;
use constants::{Constant, constants_of};
use literals::TestFile;
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use scopes::Names;
use serde_json::{Value, json};
use sight::Viewer;
use values::{Key, Literal};

const STATEMENT_WINDOW: usize = 400;
const NAME_WINDOW: usize = 64;

pub struct Text<'a> {
    pub display: &'a str,
    pub text: &'a str,
    pub kotlin: bool,
}

type ByValue<'c, 'a> = FxHashMap<Key<'a>, Vec<&'c Constant<'a>>>;

fn depth_step(text: &str) -> i32 {
    match text {
        "(" | "[" => 1,
        ")" | "]" => -1,
        _ => 0,
    }
}

fn data(value: Literal, copied: &[&Constant]) -> Value {
    let copied: Vec<Value> = copied
        .iter()
        .map(|constant| json!({ "name": constant.display_name(), "file": constant.file }))
        .collect();
    match value {
        Literal::Text(text) => json!({ "text": text, "copied": copied }),
        Literal::Number(number) => json!({ "number": number, "copied": copied }),
    }
}

fn file_rows(test: &Text, constants: &ByValue) -> Vec<Row> {
    let tokens = tokenize(test.text, test.kotlin);
    let header = read_header(&Layout::new(&tokens, test.kotlin));
    let file = TestFile {
        kotlin: test.kotlin,
        tokens: &tokens,
    };
    let viewer = Viewer {
        kotlin: test.kotlin,
        package: &header.package_name,
        imports: &header.imports,
    };
    let names = Names::of(&tokens);
    let writes = |name: &str| names.between(name, header.end, tokens.len());
    let literals = file.literals(header.end).into_iter();
    let rows = literals.filter_map(|(index, value)| {
        let same = constants.get(&value.key())?;
        let scope = names.scope_at(index);
        let is_near = |name: &str| matches!(value, Literal::Text(_)) || names.in_scope(name, &scope);
        let copied: Vec<(&Constant, Vec<&str>)> = same
            .iter()
            .filter_map(|constant| Some((*constant, viewer.mentions(constant, writes)?)))
            .filter(|(constant, mentions)| {
                mentions.iter().any(|name| is_near(name)) || viewer.owner_names(constant).into_iter().any(is_near)
            })
            .collect();
        let statement = file.statement(index);
        let named = copied
            .iter()
            .flat_map(|(_, mentions)| mentions)
            .any(|name| names.between(name, statement.start, statement.end));
        let copied: Vec<&Constant> = copied.into_iter().map(|(constant, _)| constant).collect();
        (!copied.is_empty() && !named).then(|| row(test.display, tokens[index].line, data(value, &copied)))
    });
    rows.collect()
}

/// The copies in the test files of the constants in the main files.
pub fn rows(main: &[Text], tests: &[Text]) -> Vec<Row> {
    if tests.is_empty() {
        return Vec::new();
    }
    let constants: Vec<Constant> = main
        .par_iter()
        .flat_map_iter(|file| constants_of(file.display, file.text, file.kotlin))
        .collect();
    if constants.is_empty() {
        return Vec::new();
    }
    let mut by_value = ByValue::default();
    for constant in constants.iter().filter(|constant| !constant.value.is_trivial()) {
        by_value.entry(constant.value.key()).or_default().push(constant);
    }
    tests
        .par_iter()
        .flat_map_iter(|test| file_rows(test, &by_value))
        .collect()
}
