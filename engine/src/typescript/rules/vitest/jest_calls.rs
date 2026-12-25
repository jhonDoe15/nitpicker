//! valid-title and valid-describe-callback of eslint-plugin-jest 29.17.0 (MIT), with the plugin's messages, report
//! places and the two fixes of valid-title. The preset gives both rules no options, so the port reads none: a group
//! that gives options keeps the rules on the plugin.
use super::calls::{Calls, Kind, Parsed};
use super::{Found, Place};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::testing_library::nodes::{accessor, string_node};
use regex::Regex;
use std::sync::OnceLock;

pub const TITLE: &str = "jest/valid-title";
pub const DESCRIBE: &str = "jest/valid-describe-callback";

const NAME_AND_CALLBACK: &str = "Describe requires name and callback arguments";
const RETURN_IN_DESCRIBE: &str = "Unexpected return statement in describe callback";

/// The call rules of this file that a file turns on.
pub struct JestCalls {
    title: bool,
    describe: bool,
}

/// `isFunction` of the plugin: a function expression or an arrow, not a declaration.
pub fn is_function_expression(node: Node) -> bool {
    node.is("FunctionExpression") || node.is("ArrowFunctionExpression")
}

fn is_string(node: Option<Node>) -> bool {
    string_node(node).is_some()
}

/// `doesBinaryExpressionContainStringNode`.
fn has_string_operand(binary: Node) -> bool {
    if is_string(binary.node("right")) {
        return true;
    }
    match binary.node("left") {
        Some(left) if left.is("BinaryExpression") => has_string_operand(left),
        left => is_string(left),
    }
}

/// `quoteStringValue`: a template as a backtick-quoted raw text, a string literal as written.
fn quoted(argument: Node, title: &str, source: &str) -> String {
    if argument.is("TemplateLiteral") {
        format!("`{title}`")
    } else {
        source[argument.start() as usize..argument.end() as usize].to_string()
    }
}

fn is_quote(character: char) -> bool {
    matches!(character, '`' | '\'' | '"')
}

/// The `accidentalSpace` fix: `/^([`'"]) +?/u` drops the first space after the opening quote, and `/ +?([`'"])$/u`,
/// which matches from the leftmost space that can reach the closing quote, drops every space before it.
fn without_spaces(text: &str) -> String {
    let mut text = text.to_string();
    if let Some(first) = text.chars().next().filter(|first| is_quote(*first))
        && text[first.len_utf8()..].starts_with(' ')
    {
        text.remove(first.len_utf8());
    }
    if let Some(last) = text.chars().last().filter(|last| is_quote(*last)) {
        let body = &text[..text.len() - last.len_utf8()];
        let kept = body.trim_end_matches(' ');
        if kept.len() < body.len() {
            text = format!("{kept}{last}");
        }
    }
    text
}

/// The `duplicatePrefix` fix: `/^([`'"]).+? /u` drops the text after the opening quote up to the first space that has
/// at least one character before it on the same line.
fn without_prefix(text: &str) -> String {
    let mut characters = text.char_indices();
    let Some((_, first)) = characters.next().filter(|(_, first)| is_quote(*first)) else {
        return text.to_string();
    };
    let Some((second, character)) = characters.next() else {
        return text.to_string();
    };
    if matches!(character, '\n' | '\r' | '\u{2028}' | '\u{2029}') {
        return text.to_string();
    }
    let rest = &text[second + character.len_utf8()..];
    let line_end = rest.find(['\n', '\r', '\u{2028}', '\u{2029}']).unwrap_or(rest.len());
    match rest[..line_end].find(' ') {
        Some(space) => format!("{first}{}", &rest[space + 1..]),
        None => text.to_string(),
    }
}

/// JavaScript's `trim`: Unicode white space and the byte order mark.
fn trimmed(title: &str) -> &str {
    title.trim_matches(|character: char| character.is_whitespace() || character == '\u{feff}')
}

fn unknown_specifier(title: &str) -> Option<String> {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    let pattern = PATTERN.get_or_init(|| Regex::new(r"%[^psdifjo#$%]").expect("pattern"));
    pattern
        .find(&title.replace("%%", ""))
        .map(|found| found.as_str().to_string())
}

fn range(node: Node) -> Place {
    Place::Range(node.start(), node.end())
}

/// `paramsLocation`: from the start of the first node to the end of the last.
fn span(nodes: &[Node]) -> Option<Place> {
    Some(Place::Range(nodes.first()?.start(), nodes.last()?.end()))
}

impl JestCalls {
    pub fn new(on: &[&str]) -> Option<Self> {
        let rules = JestCalls {
            title: on.contains(&TITLE),
            describe: on.contains(&DESCRIBE),
        };
        (rules.title || rules.describe).then_some(rules)
    }

    pub fn call<'v>(&self, node: Node<'v>, calls: &mut Calls<'_, '_, 'v>, source: &str, found: &mut Found) {
        let Some(parsed) = calls.call(node) else { return };
        let Parsed::Call(call) = &*parsed else { return };
        if self.title && matches!(call.kind, Kind::Describe | Kind::Test) {
            title(node, call.kind, &call.name, &call.members, source, found);
        }
        if self.describe && call.kind == Kind::Describe {
            describe_callback(node, &call.members, found);
        }
    }
}

fn title(node: Node, kind: Kind, name: &str, members: &[Node], source: &str, found: &mut Found) {
    let Some(argument) = node.nodes("arguments").first().copied() else {
        return;
    };
    let Some(title) = string_node(Some(argument)) else {
        let joined = argument.is("BinaryExpression") && has_string_operand(argument);
        if !joined && !argument.is("TemplateLiteral") {
            found.push((TITLE, range(argument), "Title must be a string".to_string()));
        }
        return;
    };
    if title.is_empty() {
        let function = if kind == Kind::Describe { "describe" } else { "test" };
        found.push((TITLE, range(node), format!("{function} should not have an empty title")));
        return;
    }
    let each = members
        .iter()
        .find(|member| accessor(Some(**member)).as_deref() == Some("each"));
    if each
        .and_then(Node::parent)
        .and_then(|parent| parent.parent())
        .is_some_and(|grand| grand.is("CallExpression"))
        && let Some(specifier) = unknown_specifier(&title)
    {
        found.push((
            TITLE,
            range(argument),
            format!("\"{specifier}\" is not a valid format specifier"),
        ));
    }
    let text = quoted(argument, &title, source);
    let (start, end) = (argument.start(), argument.end());
    if trimmed(&title).len() != title.len() {
        found.push((
            TITLE,
            Place::Fix(start, end, without_spaces(&text)),
            "should not have leading or trailing spaces".to_string(),
        ));
    }
    let unprefixed = name.strip_prefix(['f', 'x']).unwrap_or(name);
    if title
        .split(' ')
        .next()
        .is_some_and(|word| word.to_lowercase() == unprefixed)
    {
        found.push((
            TITLE,
            Place::Fix(start, end, without_prefix(&text)),
            "should not have duplicate prefix".to_string(),
        ));
    }
}

fn describe_callback(node: Node, members: &[Node], found: &mut Found) {
    let arguments = node.nodes("arguments");
    if arguments.is_empty() {
        found.push((DESCRIBE, range(node), NAME_AND_CALLBACK.to_string()));
        return;
    }
    let Some(callback) = arguments.get(1).copied() else {
        found.extend(span(&arguments).map(|place| (DESCRIBE, place, NAME_AND_CALLBACK.to_string())));
        return;
    };
    if !is_function_expression(callback) {
        found.extend(span(&arguments).map(|place| (DESCRIBE, place, "Second argument must be function".to_string())));
        return;
    }
    if callback.flag("async") {
        found.push((DESCRIBE, range(callback), "No async describe callback".to_string()));
    }
    let params = callback.nodes("params");
    if members
        .iter()
        .all(|member| accessor(Some(*member)).as_deref() != Some("each"))
        && !params.is_empty()
    {
        found.extend(span(&params).map(|place| {
            (
                DESCRIBE,
                place,
                "Unexpected argument(s) in describe callback".to_string(),
            )
        }));
    }
    let Some(body) = callback.node("body") else { return };
    let chained_call = body.is("ChainExpression")
        && body
            .node("expression")
            .is_some_and(|expression| expression.is("CallExpression"));
    if body.is("CallExpression") || chained_call {
        found.push((DESCRIBE, range(callback), RETURN_IN_DESCRIBE.to_string()));
    }
    if body.is("BlockStatement") {
        for statement in body
            .nodes("body")
            .into_iter()
            .filter(|statement| statement.is("ReturnStatement"))
        {
            found.push((DESCRIBE, range(statement), RETURN_IN_DESCRIBE.to_string()));
        }
    }
}
