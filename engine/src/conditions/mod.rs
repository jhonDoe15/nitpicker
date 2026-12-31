//! The rules about conditions that all languages with a language-neutral tree share: what the code before a
//! condition already decides about it, the shorter form it has, the whole-number operations that go wrong for values
//! that reach them, the results of calls that a comparison misreads, and the branches that do the same.
mod coercions;
mod decided;
mod facts;
mod flow;
mod node;
mod reading;
mod shorter;
mod slips;
#[cfg(test)]
mod tests;
mod unit;
mod walk;
mod widths;

use crate::branches::{self, branch_findings};
use crate::engine::guard;
use crate::near::text::json_text;
use decided::{Found, Part, decided_conditions};
use node::Node;
pub(crate) use node::Tree;
use node::neutral::{addressed_names, neutral};
pub(crate) use node::raw::{read as read_tree, tree_of};
use rayon::prelude::*;
use reading::modelled;
use shorter::{Shorter, shorter_conditions};
use slips::results::result_slips;
use slips::{Slip, integer_slips};
use std::fmt::Write as _;
use std::io::Write as _;
use unit::Shared;
pub(crate) use unit::{Rule, Unit};

type Modelled = Result<Tree, String>;

fn input_problem(problem: impl std::fmt::Display) -> ! {
    crate::cli::fail(&format!("condition-rules input: {problem}"))
}

fn units_in(text: &str) -> Vec<Unit> {
    let lines: Vec<&str> = text.lines().collect();
    if !lines.len().is_multiple_of(2) {
        input_problem("a unit without a tree");
    }
    lines
        .par_chunks(2)
        .map(|unit| unit::read(unit[0], unit[1]).unwrap_or_else(|problem| input_problem(problem)))
        .collect()
}

fn field(line: &mut String, name: &str, value: &str) {
    write!(line, ",\"{name}\":").expect("write");
    json_text(line, Some(value));
}

/// The start of a row: the rule, the index of the unit and the line of the place.
fn row(rule: Rule, at: usize, place: Option<&Node>) -> String {
    row_at(rule, at, place.and_then(|place| place.start))
}

fn row_at(rule: Rule, at: usize, start: Option<i64>) -> String {
    let mut line = format!("{{\"rule\":\"{}\",\"unit\":{at}", rule.id());
    if let Some(start) = start {
        write!(line, ",\"line\":{start}").expect("write");
    }
    line
}

fn decided_line(at: usize, found: &Found) -> String {
    let mut line = row(Rule::DecidedCondition, at, Some(&found.node));
    field(&mut line, "condition", &found.node.shown());
    field(&mut line, "verdict", if found.holds { "true" } else { "false" });
    let part = match found.part {
        Part::Condition => "condition",
        Part::Operand => "operand",
        Part::Value => "value",
    };
    field(&mut line, "part", part);
    field(&mut line, "reason", &found.reason);
    line + "}"
}

fn slip_line(rule: Rule, at: usize, slip: &Slip) -> String {
    let mut line = row(rule, at, Some(&slip.node));
    if let Some(text) = &slip.node.text {
        field(&mut line, "text", text);
    }
    field(&mut line, "subject", &slip.subject);
    field(&mut line, "fix", slip.fix);
    line + "}"
}

fn shorter_line(at: usize, shorter: &Shorter) -> String {
    let mut line = row(Rule::ShorterCondition, at, Some(&shorter.node));
    field(&mut line, "condition", &shorter.condition);
    field(&mut line, "form", &shorter.form);
    field(&mut line, "reason", &shorter.reason);
    line + "}"
}

fn branch_line(at: usize, found: &branches::Found) -> String {
    let mut line = row_at(Rule::DuplicateBranch, at, found.line);
    field(&mut line, "identity", &found.identity);
    field(&mut line, "subject", &found.subject);
    field(&mut line, "fix", &found.fix);
    write!(line, ",\"repeat\":{}}}", found.is_repeat).expect("write");
    line
}

fn branch_lines(at: usize, unit: &Unit) -> Vec<String> {
    let function = branches::Function {
        file: &unit.file,
        tree: &neutral(&unit.tree),
        addressed: addressed_names(&unit.tree),
    };
    let found = branch_findings(&function);
    found.iter().map(|found| branch_line(at, found)).collect()
}

/// What a rule finds in a unit; `source` is its tree with what is known about its values.
fn found_by(rule: Rule, at: usize, source: &Modelled, unit: &Unit, shared: &Shared) -> Result<Vec<String>, String> {
    let slips = |found: Vec<Slip>| found.iter().map(|slip| slip_line(rule, at, slip)).collect();
    let found = |source: &Tree| match rule {
        Rule::DecidedCondition => decided_conditions(source, unit, shared)
            .iter()
            .map(|found| decided_line(at, found))
            .collect(),
        Rule::DuplicateBranch => branch_lines(at, unit),
        Rule::IntegerSlip => slips(integer_slips(source, unit, shared)),
        Rule::ResultSlip => slips(result_slips(unit)),
        Rule::ShorterCondition => shorter_conditions(unit)
            .iter()
            .map(|shorter| shorter_line(at, shorter))
            .collect(),
    };
    let source = if rule.reads_values() {
        source.as_ref().map_err(String::clone)?
    } else {
        &unit.tree
    };
    guard::caught(|| found(source))
}

fn lines_of(at: usize, unit: &Unit, shared: &Shared) -> Vec<String> {
    if !unit.tree.is("function") {
        return Vec::new();
    }
    let source = if unit.rules.iter().any(|rule| rule.reads_values()) {
        guard::caught(|| modelled(unit, shared))
    } else {
        Ok(unit.tree.clone())
    };
    let lines = unit.rules.iter().flat_map(|rule| {
        found_by(*rule, at, &source, unit, shared).unwrap_or_else(|reason| {
            let mut line = row(*rule, at, None);
            field(&mut line, "crash", &reason);
            vec![line + "}"]
        })
    });
    lines.collect()
}

/// What the rules find in each unit: a line for each finding.
pub(crate) fn rows(units: &[Unit]) -> Vec<Vec<String>> {
    let shared = Shared::of(units);
    units
        .par_iter()
        .enumerate()
        .map(|(at, unit)| lines_of(at, unit, &shared))
        .collect()
}

/// `condition-rules`: each unit is a line with what is known about it and a line with its tree. Each output line is a
/// finding of the unit at its index, or why a rule could not check it.
pub fn run(args: &[String]) {
    let (input, out) = crate::cli::in_and_out("condition-rules", args);
    let units = units_in(&crate::cli::args::read(&input));
    let mut sink = crate::cli::args::sink(Some(&out));
    for line in rows(&units).iter().flatten() {
        writeln!(sink, "{line}").expect("write");
    }
    sink.flush().expect("write");
}
