//! `no-truncating-pair-split`: a key and a value read from two parts of a split on `:` or `=`, which drops the text
//! after the second separator. Ported from `no-truncating-pair-split.mts`.
use super::{SplitCall, constant_text, is_number, source, split_call_of};
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::is_function_node;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "no-truncating-pair-split";
const SEPARATORS: [&str; 2] = [":", "="];
const EQUALITY: [&str; 4] = ["===", "!==", "==", "!="];

static CLOCK_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:h|m|s|hh|mm|ss|hours?|minutes?|mins?|seconds?|secs?|hrs?)$").expect("pattern")
});
static CLOCK_SOURCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)time|clock|duration|hhmm|ratio|aspect").expect("pattern"));
static COORDINATE_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)coordinates?$|^gav$").expect("pattern"));
static KEY_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"([:=])["'`]$"#).expect("pattern"));

fn message(separator: &str) -> String {
    format!(
        "This reads two parts of a split on `{separator}`, so a value that contains `{separator}` (a URL, a message, a base64 `=`) loses everything after its second one. Cut at the first separator: `const i = text.indexOf(\"{separator}\")` then `text.slice(0, i)` and `text.slice(i + 1)`, or `const [key, ...rest] = text.split(\"{separator}\")` with `rest.join(\"{separator}\")`. A limit does not help in JavaScript, `split(sep, 2)` also drops the rest. A format that cannot hold the separator twice takes an exception."
    )
}

fn is_coordinate_read(split: &SplitCall) -> bool {
    let receiver = split.receiver;
    let name = match receiver.kind() {
        "Identifier" => receiver.name(),
        "MemberExpression" => receiver.node("property").and_then(|property| property.name()),
        _ => None,
    };
    split.separator == ":" && name.is_some_and(|name| COORDINATE_NAME.is_match(&name))
}

fn pattern_name(element: Option<Node>) -> String {
    let target = element.and_then(|element| {
        if element.is("AssignmentPattern") {
            element.node("left")
        } else {
            Some(element)
        }
    });
    target
        .filter(|target| target.is("Identifier"))
        .and_then(|target| target.name())
        .map(|name| name.into_owned())
        .unwrap_or_default()
}

fn is_truncating_pattern(pattern: Node) -> bool {
    let elements = pattern.list("elements");
    let [first, second] = elements.as_slice() else {
        return false;
    };
    let rest = |element: &Option<Node>| element.is_some_and(|element| element.is("RestElement"));
    !rest(first)
        && !rest(second)
        && ![*first, *second]
            .into_iter()
            .any(|element| CLOCK_NAME.is_match(&pattern_name(element)))
}

fn is_compared_to_text(node: Node) -> bool {
    let Some(parent) = node.parent().filter(|parent| parent.is("BinaryExpression")) else {
        return false;
    };
    if !parent
        .text("operator")
        .is_some_and(|operator| EQUALITY.contains(&operator.as_ref()))
    {
        return false;
    }
    let other = if parent.node("left") == Some(node) {
        parent.node("right")
    } else {
        parent.node("left")
    };
    other.is_some_and(|other| other.is("Literal") && matches!(other.get("value"), Value::Text(..)))
}

fn scope_of(node: Node) -> Option<Node> {
    node.ancestors().find(|ancestor| is_function_node(*ancestor))
}

struct Keyed<'v> {
    text: String,
    scope: Option<Node<'v>>,
    separator: String,
}

fn queue<'v>(
    context: &Context,
    scopes: &Scopes<'_, 'v>,
    pending: &mut Vec<SplitCall<'v>>,
    split: Option<SplitCall<'v>>,
) {
    let Some(split) = split else { return };
    let clocked = CLOCK_SOURCE.is_match(source(context, split.receiver));
    if SEPARATORS.contains(&split.separator.as_str()) && constant_text(scopes, split.receiver).is_none() && !clocked {
        pending.push(split);
    }
}

fn keyed_prefix<'v>(context: &Context, node: Node<'v>) -> Option<Keyed<'v>> {
    let (object, name) = plain_member_any(node.node("callee")?)?;
    let first = node
        .list("arguments")
        .first()
        .copied()
        .flatten()
        .filter(|_| name == "startsWith")?;
    let separator = KEY_PREFIX
        .captures(source(context, first))?
        .get(1)?
        .as_str()
        .to_string();
    Some(Keyed {
        text: source(context, object).to_string(),
        scope: scope_of(node),
        separator,
    })
}

/// `nameOf(callee.property)` of any member, computed or not.
fn plain_member_any(callee: Node) -> Option<(Node, String)> {
    let property = callee.node("property").filter(|_| callee.is("MemberExpression"))?;
    Some((callee.node("object")?, property.name()?.into_owned()))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut pending = Vec::new();
    let mut keyed = Vec::new();
    for node in view.nodes() {
        match node.kind() {
            "CallExpression" => keyed.extend(keyed_prefix(context, node)),
            "VariableDeclarator" => {
                let id = node
                    .node("id")
                    .filter(|id| id.is("ArrayPattern") && is_truncating_pattern(*id));
                if let (Some(_), Some(init)) = (id, node.node("init")) {
                    queue(context, scopes, &mut pending, split_call_of(scopes, init));
                }
            }
            "AssignmentExpression" => {
                let left = node
                    .node("left")
                    .filter(|left| left.is("ArrayPattern") && is_truncating_pattern(*left));
                if let (Some(_), Some(right)) = (left, node.node("right")) {
                    queue(context, scopes, &mut pending, split_call_of(scopes, right));
                }
            }
            "MemberExpression"
                if node.flag("computed") && is_number(node.node("property"), 1.0) && !is_compared_to_text(node) =>
            {
                if let Some(object) = node.node("object") {
                    let split = split_call_of(scopes, object).filter(|split| !is_coordinate_read(split));
                    queue(context, scopes, &mut pending, split);
                }
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for split in pending {
        let text = source(context, split.receiver);
        let scope = scope_of(split.call);
        let tied = keyed
            .iter()
            .any(|guard| guard.text == text && guard.scope == scope && guard.separator == split.separator);
        if !tied {
            found.push((split.call.start(), split.call.end(), message(&split.separator)));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
