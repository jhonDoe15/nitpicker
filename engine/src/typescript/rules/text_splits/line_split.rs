//! `no-newline-only-line-split`: text read from a file or a comment split on `"\n"` alone. Ported from
//! `no-newline-only-line-split.mts` and `file-text.mts`.
use super::{plain_member, regex_of, scope_text, split_call_of, unchained};
use crate::typescript::rules::Context;
use crate::typescript::rules::queries::js_patterns::js_pattern;
use crate::typescript::rules::security_values::resolve_constant;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::urls::values::quasi_text;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "no-newline-only-line-split";
const MESSAGE: &str = "Split on every line terminator: `text.split(/\\r\\n|\\r|\\n/)` (`/\\r?\\n/` when only CRLF and LF matter), or normalise the line endings once where the file is read. Splitting only on `\"\\n\"` leaves a `\\r` on every line of a CRLF file, so comparisons, regular expressions and code frames are off, and text that uses `\\r` is not split at all. Text the program generated itself is fine.";
const SEARCHES: [&str; 2] = ["indexOf", "lastIndexOf"];
const FILE_READERS: [&str; 4] = ["readFile", "readFileSync", "readTextFile", "readTextFileSync"];
const TEXT_STEPS: [&str; 4] = ["toString", "trim", "trimEnd", "trimStart"];
const MAX_STEPS: usize = 8;

static LINE_ENDING_AWARE: LazyLock<Regex> = LazyLock::new(|| js_pattern(r"\\r|\\u2028|EOL|splitlines|\blines\(", false));
static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)comment").expect("pattern"));

fn is_newline_argument(node: Option<Node>) -> bool {
    let Some(node) = node else { return false };
    if node.is("Literal") {
        if matches!(node.get("value"), Value::Text(..)) {
            return node.text("value").as_deref() == Some("\n");
        }
        return regex_of(node).is_some_and(|regex| regex.text("pattern").as_deref() == Some("\\n") && regex.text("flags").as_deref() == Some(""));
    }
    node.is("TemplateLiteral") && node.nodes("expressions").is_empty() && quasi_text(node, 0) == "\n"
}

/// The receiver of `text.indexOf("\n")`, or of `text.split(/\n/)`.
fn searched_receiver(node: Node) -> Option<Node> {
    let (object, name) = plain_member(node.node("callee")?)?;
    let arguments = node.list("arguments");
    let first = arguments.first().copied().flatten();
    let search = SEARCHES.contains(&name.as_str()) && is_newline_argument(first);
    let split = name == "split" && arguments.len() == 1 && is_newline_argument(first);
    (search || split).then_some(object)
}

fn callee_name(call: Node) -> Option<String> {
    let callee = call.node("callee")?;
    if callee.is("Identifier") {
        return callee.name().map(|name| name.into_owned());
    }
    let property = callee.node("property").filter(|property| callee.is("MemberExpression") && property.is("Identifier"))?;
    property.name().map(|name| name.into_owned())
}

fn is_bun_file_text(call: Node) -> bool {
    let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else { return false };
    let text = callee.node("property").is_some_and(|property| property.is("Identifier") && property.name().as_deref() == Some("text"));
    let Some(file) = callee.node("object").map(unchained).filter(|file| text && file.is("CallExpression")) else { return false };
    let owner = file.node("callee").filter(|callee| callee.is("MemberExpression")).and_then(|callee| callee.node("object"));
    owner.is_some_and(|owner| owner.is("Identifier") && matches!(owner.name().as_deref(), Some("Bun" | "Deno")))
}

fn step_inner(call: Node) -> Option<Node> {
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    TEXT_STEPS.contains(&property.name()?.as_ref()).then(|| callee.node("object")).flatten()
}

/// `isFileText`: a file read, through `await` and text steps such as `toString()` and `trim()`.
fn is_file_text<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let mut pending = vec![node];
    let mut index = 0;
    while index < pending.len() {
        if pending.len() > MAX_STEPS {
            return false;
        }
        let Some(value) = resolve_constant(scopes, Some(pending[index])).map(unchained) else { return false };
        if value.is("CallExpression") && (callee_name(value).is_some_and(|name| FILE_READERS.contains(&name.as_str())) || is_bun_file_text(value)) {
            return true;
        }
        let inner = if value.is("AwaitExpression") {
            value.node("argument")
        } else if value.is("CallExpression") {
            step_inner(value)
        } else {
            return false;
        };
        if let Some(inner) = inner {
            pending.push(inner);
        }
        index += 1;
    }
    false
}

/// `isCommentValue`: `comment.value`.
fn is_comment_value(node: Node) -> bool {
    let value = unchained(node);
    let Some((object, name)) = plain_member(value) else { return false };
    name == "value" && COMMENT.is_match(&if object.is("Identifier") { object.name().unwrap_or_default().into_owned() } else { String::new() })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let receiver = match split_call_of(scopes, node) {
            Some(split) if split.separator == "\n" && !split.limited => Some(split.receiver),
            _ => searched_receiver(node),
        };
        let Some(receiver) = receiver else { continue };
        if (is_file_text(scopes, receiver) || is_comment_value(receiver)) && !LINE_ENDING_AWARE.is_match(scope_text(context, node)) {
            found.push((node.start(), node.end()));
        }
    }
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
