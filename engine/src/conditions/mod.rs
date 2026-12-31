//! The rules about conditions that all languages with a language-neutral tree share: what the code before a
//! condition already decides about it.
mod coercions;
mod decided;
mod facts;
mod flow;
mod node;
mod reading;
#[cfg(test)]
mod tests;
mod unit;
mod widths;

use crate::engine::guard;
use crate::near::text::json_text;
use decided::{Found, Part, decided_conditions};
use rayon::prelude::*;
use std::fmt::Write as _;
use std::io::Write as _;
use unit::{Shared, Unit};

const DECIDED: &str = "decided-condition";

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

fn decided_line(at: usize, found: &Found) -> String {
    let mut line = format!("{{\"rule\":\"{DECIDED}\",\"unit\":{at}");
    if let Some(start) = found.node.start {
        write!(line, ",\"line\":{start}").expect("write");
    }
    field(&mut line, "condition", &found.node.shown());
    field(&mut line, "verdict", if found.holds { "true" } else { "false" });
    let part = match found.part {
        Part::Condition => "condition",
        Part::Operand => "operand",
        Part::Value => "value",
    };
    field(&mut line, "part", part);
    field(&mut line, "reason", &found.reason);
    line.push('}');
    line
}

fn lines_of(at: usize, unit: &Unit, shared: &Shared) -> Vec<String> {
    if !unit.tree.is("function") || unit.excepted.iter().any(|rule| rule == DECIDED) {
        return Vec::new();
    }
    match guard::caught(|| decided_conditions(unit, shared)) {
        Ok(found) => found.iter().map(|found| decided_line(at, found)).collect(),
        Err(reason) => {
            let mut line = format!("{{\"rule\":\"{DECIDED}\",\"unit\":{at}");
            field(&mut line, "crash", &reason);
            line.push('}');
            vec![line]
        }
    }
}

fn rows(units: &[Unit]) -> Vec<String> {
    let shared = Shared::of(units);
    units
        .par_iter()
        .enumerate()
        .flat_map_iter(|(at, unit)| lines_of(at, unit, &shared))
        .collect()
}

/// `condition-rules`: each unit is a line with what is known about it and a line with its tree. Each output line is a
/// finding of the unit at its index, or why a rule could not check it.
pub fn run(args: &[String]) {
    let (input, out) = crate::cli::in_and_out("condition-rules", args);
    let units = units_in(&crate::cli::args::read(&input));
    let mut sink = crate::cli::args::sink(Some(&out));
    for line in rows(&units) {
        writeln!(sink, "{line}").expect("write");
    }
    sink.flush().expect("write");
}
