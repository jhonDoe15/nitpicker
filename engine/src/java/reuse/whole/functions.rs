//! The rules that read what the functions of a project do: near duplicates, conditions and branches.
use super::{COMMAND, Source};
use crate::conditions::{self, Rule};
use crate::engine::guard;
use crate::near::text::{json_text, lone_unit, mapped_surrogates, split_reserved};
use crate::near::units::{TreeNode, Unit};
use crate::near::{report, search, tree};
use crate::project::exceptions::Exceptions;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use std::collections::HashSet;

const NEAR_DUPLICATE: &str = "near-duplicate";

/// A function that the caller has read, a Kotlin one.
#[derive(Deserialize)]
struct Given<'g> {
    name: String,
    start: i64,
    end: i64,
    tokens: i64,
    #[serde(rename = "final")]
    is_final: bool,
    #[serde(borrow)]
    tree: &'g RawValue,
}

/// A function with its tree as each group of rules reads it.
pub struct Function {
    pair: report::Read,
    tree: conditions::Tree,
}

/// A file whose functions could not be read.
#[derive(Serialize, Debug, PartialEq)]
pub struct Unread {
    pub file: String,
    pub reason: String,
}

#[derive(Default)]
pub struct Checked {
    /// A line for each finding, and for each function that one of them points to by its number.
    pub lines: Vec<String>,
    pub functions: usize,
    pub unread: Vec<Unread>,
    /// Why the near duplicates could not be told.
    pub near_duplicate_failure: Option<String>,
    /// Why the condition rules could not run.
    pub condition_failure: Option<String>,
}

fn split_texts(node: &mut TreeNode) {
    for text in [&mut node.value, &mut node.text, &mut node.item].into_iter().flatten() {
        *text = split_reserved(text).into_owned();
    }
    node.children.iter_mut().for_each(split_texts);
}

fn from_unit(unit: Unit) -> Function {
    Function {
        tree: conditions::tree_of(&unit.tree),
        pair: report::Read {
            tree: tree::from_unit(&unit.tree),
            file: split_reserved(&unit.file).into_owned(),
            name: split_reserved(&unit.name).into_owned(),
            start: unit.start.map(i64::from).unwrap_or_default(),
            end: unit.end.map(i64::from).unwrap_or_default(),
            tokens: i64::try_from(unit.tokens).unwrap_or(i64::MAX),
            is_final: unit.is_final,
            is_test: false,
        },
    }
}

/// The function of its JSON, in which half surrogate pairs may stand alone.
fn from_given(json: &str, file: &str) -> Result<Function, serde_json::Error> {
    let json = mapped_surrogates(json);
    let given: Given = serde_json::from_str(&json)?;
    let tree = given.tree.get();
    Ok(Function {
        tree: conditions::read_tree(tree)?,
        pair: report::Read {
            tree: search::read_tree(tree)?,
            file: split_reserved(file).into_owned(),
            name: given.name,
            start: given.start,
            end: given.end,
            tokens: given.tokens,
            is_final: given.is_final,
            is_test: false,
        },
    })
}

/// The functions of a file that the caller has read.
pub fn given(functions: &[&RawValue], file: &str) -> Result<Vec<Function>, String> {
    let read = || {
        functions
            .iter()
            .map(|function| from_given(function.get(), file))
            .collect()
    };
    let read: Result<Vec<Function>, serde_json::Error> = guard::file(COMMAND, file, read)?;
    read.map_err(|problem| problem.to_string())
}

fn parsed(source: &Source) -> Result<Vec<Function>, String> {
    if source.display.ends_with(".kt") {
        return Err("a Kotlin file comes without its functions".to_string());
    }
    let has_reserved = source.text.chars().any(|character| lone_unit(character).is_some());
    let read = || {
        let mut units = super::super::parse_units(&source.text, &source.display)?;
        if has_reserved {
            units.iter_mut().for_each(|unit| split_texts(&mut unit.tree));
        }
        Ok(units.into_iter().map(from_unit).collect())
    };
    guard::file(COMMAND, &source.display, read)?
}

fn near_duplicates(pairs: Vec<report::Read>, excepted: &HashSet<String>) -> Vec<String> {
    let lines = report::report_of(pairs, excepted);
    lines
        .iter()
        .map(|line| format!("{{\"nearDuplicate\":{line}}}"))
        .collect()
}

fn name_line(at: usize, unit: &conditions::Unit) -> String {
    let mut line = format!("{{\"function\":{at},\"file\":");
    json_text(&mut line, Some(&unit.file));
    line.push_str(",\"name\":");
    json_text(&mut line, Some(&unit.name));
    line + "}"
}

fn condition_lines(units: &[conditions::Unit]) -> Vec<String> {
    let rows = conditions::rows(units);
    let found = units
        .iter()
        .zip(rows)
        .enumerate()
        .filter(|(_, (_, rows))| !rows.is_empty());
    found
        .flat_map(|(at, (unit, rows))| {
            let rows = rows.into_iter().map(|row| format!("{{\"condition\":{row}}}"));
            std::iter::once(name_line(at, unit)).chain(rows)
        })
        .collect()
}

/// The findings of one group of rules, or why it could not run.
fn guarded(lines: &mut Vec<String>, check: impl FnOnce() -> Vec<String>) -> Option<String> {
    guard::caught(check).map(|found| lines.extend(found)).err()
}

/// Checks the functions of the files, in the order of the files. Copies among `test_code` are left out.
pub fn checked(files: Vec<Source>, test_code: &[String], exceptions: &Exceptions) -> Checked {
    let test_code: HashSet<&str> = test_code.iter().map(String::as_str).collect();
    let read: Vec<(String, Result<Vec<Function>, String>)> = files
        .into_par_iter()
        .map(|mut source| {
            let functions = source.functions.take().unwrap_or_else(|| parsed(&source));
            (source.display, functions)
        })
        .collect();
    let mut checked = Checked::default();
    let (mut pairs, mut units, mut excepted) = (Vec::new(), Vec::new(), HashSet::new());
    for (file, functions) in read {
        let functions = match functions {
            Ok(functions) => functions,
            Err(reason) => {
                checked.unread.push(Unread { file, reason });
                continue;
            }
        };
        let is_asked = |rule: &Rule| !exceptions.excepts(rule.id(), &[&file]);
        let rules: Vec<Rule> = Rule::ALL.into_iter().filter(is_asked).collect();
        if exceptions.excepts(NEAR_DUPLICATE, &[&file]) {
            excepted.insert(split_reserved(&file).into_owned());
        }
        let is_test = test_code.contains(&*file);
        for Function { pair, tree } in functions {
            units.push(conditions::Unit::of(&pair, rules.clone(), tree));
            pairs.push(report::Read { is_test, ..pair });
        }
    }
    checked.functions = units.len();
    checked.condition_failure = guarded(&mut checked.lines, || condition_lines(&units));
    drop(units);
    checked.near_duplicate_failure = guarded(&mut checked.lines, || near_duplicates(pairs, &excepted));
    checked
}
