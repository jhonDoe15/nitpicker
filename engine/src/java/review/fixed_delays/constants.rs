//! The constants of a file whose value is a number, as milliseconds where they name a duration.
use super::words_before;
use crate::java::review::source::{At, Source, Span};
use regex::Regex;
use rustc_hash::FxHashMap;
use std::sync::OnceLock;

pub type Constants<'a> = FxHashMap<&'a str, f64>;

pub fn read<'a>(source: &Source<'a>) -> Constants<'a> {
    let mut constants = Constants::default();
    for name in 0..source.len() {
        if !source.is_name(name) {
            continue;
        }
        let Some(assign) = assignment_of(source, name).filter(|_| is_constant(source, name)) else {
            continue;
        };
        let value = Span::new(assign + 1, value_end(source, assign));
        if let Some(value) = evaluate(source, &constants, value) {
            constants.insert(source.text(name), value);
        }
    }
    constants
}

fn assignment_of(source: &Source, name: At) -> Option<At> {
    match source.text(name + 1) {
        "=" => Some(name + 1),
        ":" if source.kotlin => (name + 2..name + 6).find(|index| source.text(*index) == "="),
        _ => None,
    }
}

fn is_constant(source: &Source, name: At) -> bool {
    let has = |wanted: &str| words_before(source, name).any(|word| word == wanted);
    if source.kotlin {
        has("const") || (source.opener(name) == -1 && has("val"))
    } else {
        has("static") && has("final")
    }
}

fn value_end(source: &Source, assign: At) -> At {
    (assign + 2..source.len())
        .find(|at| matches!(source.text(*at), ";" | "}") || source.starts_line(*at))
        .unwrap_or(source.len())
}

/// The value of a sum of products of numbers and known constants.
pub fn evaluate(source: &Source, constants: &Constants, span: Span) -> Option<f64> {
    source.joined(span).split('+').try_fold(0.0, |total, term| {
        let product = term
            .split('*')
            .try_fold(1.0, |total, operand| Some(total * operand_value(operand, constants)?))?;
        Some(total + product)
    })
}

fn operand_value(text: &str, constants: &Constants) -> Option<f64> {
    static FORMS: OnceLock<[Regex; 2]> = OnceLock::new();
    let [number, named] = FORMS.get_or_init(|| {
        [
            r"^([0-9][0-9_]*(?:\.[0-9][0-9_]*)?)[lLfFdDuU]*(?:\.(milliseconds|seconds|minutes|hours))?$",
            r"^([0-9A-Za-z_]+)\.(milliseconds|seconds|minutes|hours)$",
        ]
        .map(|form| Regex::new(form).expect("form"))
    });
    let millis_per = |unit: Option<regex::Match>| match unit.map(|unit| unit.as_str()) {
        Some("seconds") => 1000.0,
        Some("minutes") => 60_000.0,
        Some("hours") => 3_600_000.0,
        _ => 1.0,
    };
    if let Some(found) = number.captures(text) {
        let value: f64 = found[1].replace('_', "").parse().ok()?;
        return Some(value * millis_per(found.get(2)));
    }
    if let Some(found) = named.captures(text) {
        return constants.get(&found[1]).map(|value| value * millis_per(found.get(2)));
    }
    let name = text.rsplit_once('.').map_or(text, |(_, name)| name);
    constants.get(name).copied()
}
