//! The rules that read where a regular expression goes, not only what it says: no-useless-flag, no-missing-g-flag,
//! no-useless-dollar-replacements, and with the pattern no-lazy-ends and no-useless-non-capturing-group.
mod dollars;
mod flags;
mod missing_g;
mod pattern;

use super::super::Found;
use super::super::ast::Pattern;
use super::super::source::strings::value_range;
use super::super::source::values::{is_regex_literal, string_literal};
use super::super::usage::types::{Comments, Tracker};
use crate::engine::finding::Finding;
use crate::typescript::rules::support::static_value::calls::take_unsure;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::{Context, Reported};
pub use pattern::check as check_pattern;
use std::collections::HashMap;

const USELESS_FLAG: &str = "regexp/no-useless-flag";
const MISSING_G: &str = "regexp/no-missing-g-flag";
const DOLLARS: &str = "regexp/no-useless-dollar-replacements";

/// The built-ins the type tracker knows that ESLint declares unless a group turns them off; `RegExp` and the global
/// objects come with `regexp/globals`.
const TRACKED_BUILT_INS: [&str; 22] = [
    "String",
    "Number",
    "Boolean",
    "BigInt",
    "Array",
    "Object",
    "Function",
    "Map",
    "Set",
    "isFinite",
    "isNaN",
    "parseFloat",
    "parseInt",
    "decodeURI",
    "decodeURIComponent",
    "encodeURI",
    "encodeURIComponent",
    "escape",
    "unescape",
    "undefined",
    "Infinity",
    "NaN",
];

/// A range of the file in bytes, as reports are placed.
pub type Span = (u32, u32);

/// Runs the rules that read the whole file; false when the file goes back to ESLint.
pub fn check(context: &mut Context, found: &[Found], parsed: &[Option<Pattern>], globals: &[String]) -> bool {
    let Some((view, scopes)) = context.estree else {
        return true;
    };
    if ![USELESS_FLAG, MISSING_G, DOLLARS]
        .iter()
        .any(|rule| context.selected.contains(rule))
    {
        return true;
    }
    let text = context.file.text;
    let ends: HashMap<u32, (u32, bool)> = context
        .file
        .program
        .comments
        .iter()
        .map(|comment| (comment.span.end, (comment.span.start, comment.is_block())))
        .collect();
    let comments = Comments { text, ends };
    let off: Vec<&str> = context
        .setting("regexp/globals-off")
        .unwrap_or_default()
        .split(',')
        .collect();
    let mut known: Vec<String> = globals.to_vec();
    known.extend(
        TRACKED_BUILT_INS
            .iter()
            .filter(|name| !off.contains(name))
            .map(|name| name.to_string()),
    );
    let tracker = Tracker::new(scopes, &comments, &known);
    let mut reports = Vec::new();
    take_unsure();
    if context.selected.contains(&MISSING_G) {
        missing_g::check(scopes, &tracker, found, &mut reports);
    }
    if context.selected.contains(&USELESS_FLAG) {
        flags::check(text, scopes, &tracker, view.program(), found, parsed, &mut reports);
    }
    if context.selected.contains(&DOLLARS) && !dollars::check(text, scopes, &tracker, view, &mut reports) {
        return false;
    }
    if tracker.unsure.get() || take_unsure() {
        return false;
    }
    for (rule, span, message) in reports {
        report(context, rule, span, message);
    }
    true
}

fn place(context: &Context, offset: u32) -> (usize, usize) {
    let file = context.file;
    let line = file.lines.line(offset) as usize;
    let column = file.lines.column_utf16(file.text, offset) as usize + 1;
    let mark = usize::from(line == 1 && file.text.starts_with('\u{feff}') && offset > 0);
    (line, column - mark)
}

fn report(context: &mut Context, rule: &str, (start, end): Span, message: String) {
    let (line, column) = place(context, start);
    let finding = Finding {
        file: context.display().to_string(),
        line,
        column,
        rule: rule.to_string(),
        message,
        symbol: None,
        priority: None,
        arguments: None,
        end: None,
    };
    let end = Some(place(context, end));
    context.findings.push(Reported {
        finding,
        end,
        conditions: Vec::new(),
        offered: Default::default(),
        halves: None,
    });
}

fn span(node: Node) -> Span {
    (node.start(), node.end())
}

fn regex_flags(literal: Node) -> Option<String> {
    match literal.get("regex") {
        Value::Node(at) => literal.view.at(at).text("flags").map(|flags| flags.into_owned()),
        _ => None,
    }
}

/// `getFlagsLocation`: the flags a literal writes, or the node that gives them.
pub fn flags_span(regexp: Node, flags: Option<Node>) -> Span {
    let range = flags.and_then(|flags| {
        if is_regex_literal(flags) {
            let length = regex_flags(flags)?.len() as u32;
            return Some((flags.end() - length, flags.end()));
        }
        string_literal(flags).map(|_| (flags.start() + 1, flags.end() - 1))
    });
    match range {
        Some((start, end)) if start == end => (start - 1, end),
        Some(range) => range,
        None => span(flags.unwrap_or(regexp)),
    }
}

/// `getFlagLocation`: one flag where the flags are written.
pub fn flag_span(text: &str, regexp: Node, flags: Option<Node>, flag: char) -> Span {
    let range = flags.and_then(|flags| {
        if is_regex_literal(flags) {
            let written = regex_flags(flags)?;
            let index = written.find(flag)? as u32;
            let start = flags.end() - written.len() as u32 + index;
            return Some((start, start + 1));
        }
        let value = string_literal(flags)?;
        let index = value.encode_utf16().position(|unit| unit == flag as u16)? as u32;
        value_range(text, flags, value.encode_utf16().count() as u32, index, index + 1)
    });
    range.unwrap_or_else(|| span(flags.unwrap_or(regexp)))
}

/// `isKnownMethodCall`: a call of a named method with the given number of arguments, none spread.
pub fn known_method<'v>(call: Node<'v>, methods: &[(&str, usize)]) -> Option<(Node<'v>, String)> {
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    let name = property.name()?.into_owned();
    let (_, count) = methods.iter().find(|(method, _)| *method == name)?;
    let arguments = call.nodes("arguments");
    if arguments.len() != *count || arguments.iter().any(|argument| argument.is("SpreadElement")) {
        return None;
    }
    let object = callee.node("object").filter(|object| !object.is("Super"))?;
    Some((object, name))
}
