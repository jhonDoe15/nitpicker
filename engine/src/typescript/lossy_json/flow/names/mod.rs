//! What the name of a call says it does with a value: store it as text, or turn it into the real thing.
pub mod database;

use crate::typescript::lossy_json::project::File;
use crate::typescript::support::words::words;
use oxc_ast::ast::{CallExpression, Expression};

/// Words of functions that turn a parsed value into the declared one.
const REVIVES: [&str; 25] = [
    "revive",
    "reviver",
    "hydrate",
    "rehydrate",
    "deserialize",
    "deserialise",
    "convert",
    "normalize",
    "normalise",
    "transform",
    "restore",
    "coerce",
    "migrate",
    "decode",
    "parse",
    "unserialize",
    "cast",
    "instance",
    "from",
    "dates",
    "date",
    "validate",
    "dayjs",
    "moment",
    "iso",
];
/// Those that change the value they are given when their result is thrown away.
const MUTATES: [&str; 9] = [
    "revive",
    "hydrate",
    "rehydrate",
    "convert",
    "normalize",
    "normalise",
    "transform",
    "restore",
    "dates",
];
/// Last words of functions that parse something smaller or do something else.
const OTHERS: [&str; 6] = ["int", "float", "uri", "component", "entries", "async"];
const DATE_LIBRARIES: [&str; 4] = ["date-fns", "dayjs", "moment", "luxon"];
const TEXT: [&str; 8] = [
    "String",
    "Boolean",
    "BigInt",
    "encodeURIComponent",
    "encodeURI",
    "parseFloat",
    "parseInt",
    "fetch",
];
const LOGS: [&str; 5] = ["log", "info", "warn", "error", "debug"];

pub fn is_revival(file: &File, name: &str, owner: Option<&Expression>) -> bool {
    let library = file.module.import(owner.and_then(root).unwrap_or(name));
    let reads_text = |source: &str| is_date_library(source) || source == "superjson" || source == "devalue";
    if library.is_some_and(|(source, _)| reads_text(source)) {
        return true;
    }
    let words = words(name);
    let other = words.last().is_some_and(|last| OTHERS.contains(&last.as_str()));
    !other && words.iter().any(|word| REVIVES.contains(&word.as_str()))
}

pub fn is_date_library(source: &str) -> bool {
    DATE_LIBRARIES.iter().any(|known| source.starts_with(known))
}

pub fn mutates(name: &str) -> bool {
    words(name).iter().any(|word| MUTATES.contains(&word.as_str()))
}

pub(super) fn root<'b>(expression: &'b Expression<'b>) -> Option<&'b str> {
    match expression.get_inner_expression() {
        Expression::Identifier(name) => Some(name.name.as_str()),
        Expression::StaticMemberExpression(member) => root(&member.object),
        Expression::CallExpression(call) => root(&call.callee),
        _ => None,
    }
}

/// The value only becomes text, is logged, or goes to something that reads the text itself.
pub fn is_stored_as_text(file: &File, call: &CallExpression, name: &str, owner: Option<&Expression>) -> bool {
    let Some(owner) = owner else {
        return TEXT.contains(&name);
    };
    let root = root(owner).unwrap_or_default();
    match (root, name) {
        ("JSON", "stringify") | ("Date", "parse") => true,
        ("console" | "logger" | "log", name) => LOGS.contains(&name),
        (_, "json" | "send") => !call.arguments.is_empty(),
        ("localStorage" | "sessionStorage", "setItem") => true,
        _ => {
            let client = crate::typescript::lossy_json::reads::clients::is_client(file, root);
            client && matches!(name, "post" | "put" | "patch") || database::is_target(file, owner)
        }
    }
}
