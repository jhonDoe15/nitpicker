//! Questions as `shared/logic` writes them (JSON terms and options), read into the solver's own types. Shared by the
//! `logic-decide` command and the corpus replay.
use super::Options;
use crate::typescript::rules::logic_terms::{Term, ValueModel};
use serde_json::Value;

const KINDS: [&str; 12] = [
    "literal",
    "name",
    "this",
    "unary",
    "binary",
    "logical",
    "conditional",
    "member",
    "index",
    "call",
    "opaque",
    "cast",
];

fn kind_of(text: &str) -> &'static str {
    KINDS
        .iter()
        .find(|kind| **kind == text)
        .copied()
        .unwrap_or_else(|| Box::leak(text.to_string().into_boxed_str()))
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

pub(crate) fn term_of(json: &Value) -> Term {
    let children = json["children"]
        .as_array()
        .map(|children| children.iter().map(term_of).collect())
        .unwrap_or_default();
    let mut term = Term::new(
        kind_of(json["kind"].as_str().unwrap_or("opaque")),
        json["value"].as_str(),
        children,
    );
    term.loose = json["loose"] == Value::Bool(true);
    term.assignment = json["assignment"] == Value::Bool(true);
    term.boolean = json["boolean"] == Value::Bool(true);
    term.integer = json["integer"] == Value::Bool(true);
    term.model = json["model"].as_str().map(model_of);
    term.bits = json["bits"].as_u64().and_then(|bits| u32::try_from(bits).ok());
    term.signed = json["signed"] == Value::Bool(true);
    term
}

pub(crate) fn options_of(row: &Value) -> Options {
    let flag = |name: &str| row["options"][name] == Value::Bool(true);
    Options {
        same_calls: flag("sameCalls"),
        integers: flag("integers"),
        non_zero_divisors: flag("nonZeroDivisors"),
    }
}
