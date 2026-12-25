//! `logging-values.mts`: the value a query-logging option gets in place of one that logs every query.
use crate::typescript::rules::Context;
use crate::typescript::rules::loop_repeats::names::is_function;
use crate::typescript::rules::security_values::{is_true, member_name, unwrapped};
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, is_plain_object, key_name, text_of};
use crate::typescript::rules::support::nodes::literal_text;
use crate::typescript::rules::support::view::Node;

const QUERY: &str = "query";
const OFF: &str = "false";
const KEPT_TYPEORM: &str = "['error', 'warn']";
const ALL_BUT_QUERY: &str = "['log', 'info', 'warn', 'error', 'schema', 'migration']";
const LOG_METHODS: [&str; 2] = ["log", "info"];
const LOGGER_OWNERS: [&str; 3] = ["console", "logger", "log"];

fn log_member(node: Node) -> bool {
    let target = unwrapped(node);
    let owner = target
        .node("object")
        .filter(|_| target.is("MemberExpression"))
        .map(unwrapped);
    let owned = owner.is_some_and(|owner| {
        owner.is("Identifier") && owner.name().is_some_and(|name| LOGGER_OWNERS.contains(&name.as_ref()))
    });
    owned && member_name(target).is_some_and(|name| LOG_METHODS.contains(&name.as_str()))
}

fn is_plain_log_function(node: Node) -> bool {
    let params = node.nodes("params");
    if !is_function(node) || params.len() > 1 || node.flag("async") || node.flag("generator") {
        return false;
    }
    let Some(body) = node.node("body") else { return false };
    let statements = if body.is("BlockStatement") {
        body.nodes("body")
    } else {
        vec![body]
    };
    let only = statements.first().copied();
    let call = only.map(|only| {
        if only.is("ExpressionStatement") {
            only.node("expression").unwrap_or(only)
        } else {
            only
        }
    });
    let param = params.first().copied().filter(|param| param.is("Identifier"));
    let Some((param, call)) = param.zip(call.filter(|call| call.is("CallExpression"))) else {
        return false;
    };
    let arguments = call.list("arguments");
    let argument = arguments
        .first()
        .copied()
        .flatten()
        .filter(|argument| argument.is("Identifier"));
    statements.len() == 1
        && call.node("callee").is_some_and(log_member)
        && arguments.len() == 1
        && argument.is_some_and(|argument| argument.name().is_some() && argument.name() == param.name())
}

fn listed_strings(array: Node) -> Option<Vec<String>> {
    array.list("elements").into_iter().map(literal_text).collect()
}

fn levels_text(context: &Context, array: Node, levels: &[&str]) -> String {
    let kept = array
        .list("elements")
        .into_iter()
        .filter(|element| !levels.contains(&literal_text(*element).unwrap_or_default().as_str()));
    kept.map(|element| text_of(context, element.unwrap_or(array)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn typeorm_array(context: &Context, array: Node) -> Option<String> {
    let names = listed_strings(array)?;
    if names.iter().any(|name| name == "all") {
        return Some(ALL_BUT_QUERY.to_string());
    }
    let rest = levels_text(context, array, &[QUERY]);
    Some(if rest.is_empty() {
        OFF.to_string()
    } else {
        format!("[{rest}]")
    })
}

fn replacing_value(context: &Context, value: Node, text: Option<String>) -> Option<Edit> {
    let text = text?;
    (!has_comment_in(context, value.start(), value.end())).then(|| Edit::replace(value.start(), value.end(), text))
}

fn is_all(node: Node) -> bool {
    literal_text(Some(node)).as_deref() == Some("all")
}

pub fn typeorm_logging(context: &Context, value: Node) -> Option<Edit> {
    if is_true(value) {
        return replacing_value(context, value, Some(KEPT_TYPEORM.to_string()));
    }
    if is_all(value) {
        return replacing_value(context, value, Some(ALL_BUT_QUERY.to_string()));
    }
    value
        .is("ArrayExpression")
        .then(|| replacing_value(context, value, typeorm_array(context, value)))
        .flatten()
}

pub fn sequelize_logging(context: &Context, value: Node) -> Option<Edit> {
    let quiet = is_true(value) || log_member(value) || is_plain_log_function(value);
    quiet
        .then(|| replacing_value(context, value, Some(OFF.to_string())))
        .flatten()
}

pub fn switched_off(context: &Context, value: Node) -> Option<Edit> {
    is_true(value)
        .then(|| replacing_value(context, value, Some(OFF.to_string())))
        .flatten()
}

pub fn mikro_debug(context: &Context, value: Node) -> Option<Edit> {
    if is_true(value) {
        return replacing_value(context, value, Some(OFF.to_string()));
    }
    if !value.is("ArrayExpression") || listed_strings(value).is_none() {
        return None;
    }
    let rest = levels_text(context, value, &[QUERY, "query-params"]);
    replacing_value(
        context,
        value,
        Some(if rest.is_empty() {
            OFF.to_string()
        } else {
            format!("[{rest}]")
        }),
    )
}

#[derive(PartialEq)]
enum LogEntry {
    Query,
    Kept,
    Unknown,
}

fn value_of<'v>(object: Node<'v>, key: &str) -> Option<Node<'v>> {
    let property = object
        .nodes("properties")
        .into_iter()
        .find(|each| key_name(*each).as_deref() == Some(key))?;
    property.node("value").filter(|_| property.is("Property"))
}

fn log_entry_of(entry: Option<Node>) -> LogEntry {
    if let Some(text) = literal_text(entry) {
        return if text == QUERY { LogEntry::Query } else { LogEntry::Kept };
    }
    let Some(entry) = entry.filter(|entry| is_plain_object(Some(*entry))) else {
        return LogEntry::Unknown;
    };
    let emitted = value_of(entry, "emit");
    let emit = literal_text(emitted);
    let logs_query = literal_text(value_of(entry, "level")).as_deref() == Some(QUERY);
    if logs_query && (emit.as_deref() == Some("stdout") || emitted.is_none()) {
        LogEntry::Query
    } else {
        LogEntry::Kept
    }
}

pub fn prisma_log(context: &Context, value: Node) -> Option<Edit> {
    if !value.is("ArrayExpression") {
        return None;
    }
    let elements = value.list("elements");
    let verdicts: Vec<LogEntry> = elements.iter().map(|element| log_entry_of(*element)).collect();
    if verdicts.contains(&LogEntry::Unknown) {
        return None;
    }
    let kept = elements
        .iter()
        .zip(&verdicts)
        .filter(|(_, verdict)| **verdict == LogEntry::Kept);
    let text = kept
        .map(|(element, _)| text_of(context, element.unwrap_or(value)))
        .collect::<Vec<_>>()
        .join(", ");
    replacing_value(context, value, Some(format!("[{text}]")))
}
