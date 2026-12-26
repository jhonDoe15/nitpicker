//! The edits the plugin's fix helpers (`fixes/support/`) build: removing a statement or an object property, adding
//! a property or a call argument, each refused where it would touch a comment.
use super::Edit;
use crate::typescript::rules::Context;
use crate::typescript::rules::comments::api_node::token_after;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::strings::is_space;
use crate::typescript::support::numbers::js_number;
use std::borrow::Cow;

/// `hasCommentIn`: a comment overlaps `start..end`.
pub fn has_comment_in(context: &Context, start: u32, end: u32) -> bool {
    context
        .file
        .program
        .comments
        .iter()
        .any(|comment| comment.span.start < end && start < comment.span.end)
}

/// `isDeclared`: the name resolves, from `getScope(node)`, to a variable some declaration defines.
pub fn is_declared(scopes: &Scopes, node: Node, name: &str) -> bool {
    scopes
        .find_by_name(name, node)
        .is_some_and(|symbol| !scopes.defs(symbol).is_empty())
}

/// The text of a node.
pub fn text_of<'a>(context: &Context<'a, '_>, node: Node) -> &'a str {
    &context.file.text[node.start() as usize..node.end() as usize]
}

pub(crate) fn token_char_after(context: &Context, end: u32) -> Option<(u32, char)> {
    let at = token_after(context.file.text, &context.file.program.comments, end)?;
    context.file.text[at as usize..]
        .chars()
        .next()
        .map(|character| (at, character))
}

/// A `)` follows the node, as after the callee in `(rows.reduce)(add)`: an edit that starts or ends at the end of the
/// node would split the pair.
pub fn is_closed_after(context: &Context, node: Node) -> bool {
    matches!(token_char_after(context, node.end()), Some((_, ')')))
}

/// Where the last token before `start` starts, skipping white space and comments; only one-character tokens are asked.
pub(crate) fn token_char_before(context: &Context, start: u32) -> Option<(u32, char)> {
    let text = context.file.text;
    let comments = &context.file.program.comments;
    let mut at = start as usize;
    loop {
        let trimmed = text[..at].trim_end_matches(is_space);
        at = trimmed.len();
        match comments.iter().find(|comment| comment.span.end as usize == at) {
            Some(comment) => at = comment.span.start as usize,
            None => break,
        }
    }
    let character = text[..at].chars().next_back()?;
    Some(((at - character.len_utf8()) as u32, character))
}

/// `removalRange`: the statement's whole line when nothing else is on it, else the statement.
pub fn removal_range(text: &str, start: u32, end: u32) -> (u32, u32) {
    let (start, end) = (start as usize, end as usize);
    let line_start = text.as_bytes()[..start]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |at| at + 1);
    let newline = text[end..].find('\n').map(|at| end + at);
    let line_end = newline.unwrap_or(text.len());
    let blank = |from: usize, to: usize| from > to || text[from..to].chars().all(is_space);
    if blank(line_start, start) && blank(end, line_end) {
        return (line_start as u32, newline.map_or(text.len(), |at| at + 1) as u32);
    }
    (start as u32, end as u32)
}

/// `removingStatement`.
pub fn removing_statement(context: &Context, statement: Node) -> Option<Edit> {
    if has_comment_in(context, statement.start(), statement.end()) {
        return None;
    }
    let (start, end) = removal_range(context.file.text, statement.start(), statement.end());
    Some(Edit::remove(start, end))
}

/// `appendingArgument`: after the last argument, or before the call's last token.
pub fn appending_argument(context: &Context, call: Node, text: &str) -> Option<Edit> {
    if let Some(last) = call.list("arguments").last() {
        return last.map(|last| Edit::insert(last.end(), format!(", {text}")));
    }
    let closing = if context.file.text[..call.end() as usize].ends_with([')', '>']) {
        call.end() - 1
    } else {
        let callee = call.node("callee")?;
        let last = if callee.is("MemberExpression") && !callee.flag("computed") {
            callee.node("property")?
        } else {
            callee
        };
        if !last.is("Identifier") && !last.is("PrivateIdentifier") {
            return None;
        }
        last.start()
    };
    Some(Edit::insert(closing, text))
}

fn bigint_text(digits: &str) -> String {
    let digits = digits.replace('_', "");
    let radix = match digits.get(..2).map(str::to_ascii_lowercase).as_deref() {
        Some("0x") => 16,
        Some("0o") => 8,
        Some("0b") => 2,
        _ => return digits,
    };
    u128::from_str_radix(&digits[2..], radix).map_or(digits, |value| value.to_string())
}

/// `keyName`: a non-computed property's key as `String(key.value)` gives it.
pub fn key_name(property: Node) -> Option<String> {
    if !property.is("Property") || property.flag("computed") {
        return None;
    }
    let key = property.node("key")?;
    if key.is("Identifier") {
        return key.name().map(Cow::into_owned);
    }
    if let Some(bigint) = key.text("bigint") {
        return Some(bigint_text(&bigint));
    }
    match key.get("value") {
        Value::Number(number) => Some(js_number(number)),
        _ => key
            .text("value")
            .map(Cow::into_owned)
            .or_else(|| key.text("raw").map(Cow::into_owned)),
    }
}

/// `isPlainObject` without spreads: an object literal of plain `key: value` and method entries.
pub fn is_plain_object(node: Option<Node>) -> bool {
    node.is_some_and(|node| {
        node.is("ObjectExpression")
            && node.nodes("properties").into_iter().all(|property| {
                !property.is("SpreadElement")
                    && !property.flag("computed")
                    && property.text("kind").as_deref() == Some("init")
            })
    })
}

/// `addingProperty`.
pub fn adding_property(context: &Context, object: Node, text: &str) -> Option<Edit> {
    if let Some(last) = object.nodes("properties").last() {
        return Some(Edit::insert(last.end(), format!(", {text}")));
    }
    (!has_comment_in(context, object.start(), object.end()))
        .then(|| Edit::replace(object.start(), object.end(), format!("{{ {text} }}")))
}

/// `removingProperty`: with the comma after it and the spaces after that, or the comma before it.
pub fn removing_property(context: &Context, property: Node) -> Option<Edit> {
    let next = token_char_after(context, property.end());
    let previous = token_char_before(context, property.start());
    let mut range = (property.start(), property.end());
    if let Some((at, ',')) = next {
        let after = &context.file.text[at as usize + 1..];
        let spaces = after.len() - after.trim_start_matches([' ', '\t']).len();
        range = (property.start(), at + 1 + spaces as u32);
    } else if let Some((at, ',')) = previous {
        range = (at, property.end());
    } else if let (Some((open, '{')), Some((close, '}'))) = (previous, next) {
        range = (open + 1, close);
    }
    (!has_comment_in(context, range.0, range.1)).then(|| Edit::remove(range.0, range.1))
}
