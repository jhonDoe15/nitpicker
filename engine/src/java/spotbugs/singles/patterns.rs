//! BadSyntaxForRegularExpression, measured on test code, on the first argument of `Pattern.compile` (without
//! `LITERAL` in flags known to be constant), `Pattern.matches` and `String.matches`, `replaceAll`, `replaceFirst` and
//! `split(String)`:
//! - RE_BAD_SYNTAX_FOR_REGULAR_EXPRESSION, priority 1: a known string `java.util.regex` refuses.
//! - RE_CANT_USE_FILE_SEPARATOR_AS_REGULAR_EXPRESSION, priority 1: `File.separator`, also through a local or a field.
//! - RE_POSSIBLE_UNINTENDED_PATTERN: `"."` or `"|"` given to `String.split`, `replaceFirst`, `matches` or
//!   `replaceAll`. Priority 1, but 2 for `replaceAll(".", ..)`, which is not reported when the replacement is one of
//!   `x`, `X`, `*`, `-` or a space, as in hiding a password.
//!
//! Once per line. The SARIF place is the method called.
use super::super::dumb::numbers::source::called_place;
use super::super::dumb::numbers::values::{local, local_value, whole};
use super::super::fields::field_key;
use super::super::idioms::called;
use super::{Method, Single};
use crate::java::errorprone::regex::syntax_error;
use crate::java::helpers::arguments;
use crate::java::types::expr::unwrap;
use tree_sitter::Node;

pub const SYNTAX: &str = "RE_BAD_SYNTAX_FOR_REGULAR_EXPRESSION";
pub const SEPARATOR: &str = "RE_CANT_USE_FILE_SEPARATOR_AS_REGULAR_EXPRESSION";
pub const UNINTENDED: &str = "RE_POSSIBLE_UNINTENDED_PATTERN";
pub const PATTERNS: &[&str] = &[SYNTAX, SEPARATOR, UNINTENDED];

const NAMES: &[&str] = &["compile", "matches", "replaceAll", "replaceFirst", "split"];
const LITERAL: i64 = 0x10;
const JDK: u32 = 21;
const DEPTH: usize = 4;
const HIDING: &[&str] = &["x", "X", "*", " ", "-"];

fn separator<'a>(method: &Method<'_, 'a>, node: Node<'a>, depth: usize) -> bool {
    let context = method.context;
    let node = unwrap(node);
    if depth > DEPTH || !matches!(node.kind(), "identifier" | "field_access") {
        return false;
    }
    if local(context, node) {
        return local_value(context, node).is_some_and(|value| separator(method, value, depth + 1));
    }
    if field_key(context, node).is_some_and(|(class, name)| class == "java.io.File" && name == "separator") {
        return true;
    }
    method
        .known
        .stored(node)
        .is_some_and(|values| !values.is_empty() && values.iter().all(|value| separator(method, *value, depth + 1)))
}

/// The string held by a local, a constant or a field every store of which gives the same one.
fn text<'a>(method: &Method<'_, 'a>, node: Node<'a>, depth: usize) -> Option<String> {
    if let Some(text) = method.known.text(node) {
        return Some(text);
    }
    if depth > DEPTH {
        return None;
    }
    let mut found = method
        .known
        .stored(unwrap(node))?
        .into_iter()
        .map(|value| text(method, value, depth + 1));
    let first = found.next()??;
    found.all(|other| other.as_ref() == Some(&first)).then_some(first)
}

pub fn check<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Single<'a>> {
    let (context, label) = (method.context, method.label);
    let name = (node.kind() == "method_invocation")
        .then(|| node.child_by_field_name("name"))
        .flatten()
        .map(|name| context.text(name))
        .filter(|name| NAMES.contains(name))?;
    let given = arguments(node);
    let call = context.resolver.resolve_call(node)?;
    let on_string = match (call.declaring.as_str(), name, given.len()) {
        ("java.util.regex.Pattern", "compile", 1 | 2) | ("java.util.regex.Pattern", "matches", 2) => false,
        ("java.lang.String", "matches" | "split", 1) | ("java.lang.String", "replaceAll" | "replaceFirst", 2) => true,
        _ => return None,
    };
    let pattern = given[0];
    let place = called_place(
        context,
        node,
        &called(context, &call.declaring, name, &call.method.parameters),
    );
    let single = |pattern, priority, message: String| Single {
        pattern,
        line: method.called(node),
        node,
        priority,
        message: format!("{message} in {label}"),
        place: place.clone(),
        arguments: vec![label.to_string()],
    };
    let flags = (name == "compile" && given.len() == 2).then(|| whole(context, given[1]).unwrap_or(0));
    if flags.is_some_and(|flags| flags & LITERAL != 0) {
        return None;
    }
    if separator(method, pattern, 0) {
        return Some(single(SEPARATOR, 1, "File.separator used for regular expression".to_string()));
    }
    let written = text(method, pattern, 0)?;
    if on_string && matches!(written.as_str(), "." | "|") {
        let mut priority = 1;
        if name == "replaceAll" && written == "." {
            priority = 2;
            if text(method, given[1], 0).is_some_and(|put| HIDING.contains(&put.as_str())) {
                return None;
            }
        }
        let message = "\".\" or \"|\" used for regular expression".to_string();
        return Some(single(UNINTENDED, priority, message));
    }
    let flags = u32::try_from(flags.unwrap_or(0)).unwrap_or(0);
    syntax_error(&written, flags, JDK)?;
    Some(single(SYNTAX, 1, "Invalid syntax for regular expression".to_string()))
}
