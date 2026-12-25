//! `no-truncating-split-limit`: `split(separator, limit)` whose last part is read, though JavaScript drops the text
//! after it. Ported from `no-truncating-split-limit.mts`.
use super::{is_number, regex_of};
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};

const RULE: &str = "no-truncating-split-limit";
const MESSAGE: &str = "JavaScript `split(separator, limit)` drops the text after the last part, so a value that contains the separator is cut short. Split once at `indexOf(separator)` and `slice` both sides, or use `const [head, ...rest] = text.split(separator)` and `rest.join(separator)`.";
const MIN_LIMIT: f64 = 2.0;

/// `/(?<!\\)\((?!\?)/`: an opening parenthesis that is not escaped and does not start a group with `?`.
fn has_capture_group(pattern: &str) -> bool {
    let characters: Vec<char> = pattern.chars().collect();
    (0..characters.len()).any(|at| {
        characters[at] == '(' && (at == 0 || characters[at - 1] != '\\') && characters.get(at + 1) != Some(&'?')
    })
}

fn limit_of(node: Node) -> Option<f64> {
    let callee = node
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let arguments = node.list("arguments");
    let [separator, Some(limit)] = arguments.as_slice() else {
        return None;
    };
    let captures = separator
        .and_then(regex_of)
        .is_some_and(|regex| has_capture_group(&regex.text("pattern").unwrap_or_default()));
    if name_of(callee.node("property")).as_deref() != Some("split")
        || captures
        || !limit.is("Literal")
        || limit.get("bigint") != Value::Null
    {
        return None;
    }
    match limit.get("value") {
        Value::Number(value) if value.fract() == 0.0 && value >= MIN_LIMIT => Some(value),
        _ => None,
    }
}

fn reads_last(node: Node, limit: f64) -> bool {
    let Some(user) = node.parent() else { return false };
    if user.is("MemberExpression") && user.node("object") == Some(node) {
        if user.flag("computed") {
            return is_number(user.node("property"), limit - 1.0);
        }
        let name = name_of(user.node("property"));
        return matches!(name.as_deref(), Some("pop" | "at")) && reads_last_call(user, name.as_deref() == Some("pop"));
    }
    user.is("VariableDeclarator")
        && user.node("init") == Some(node)
        && user.node("id").is_some_and(|id| destructures_last(id, limit))
}

fn reads_last_call(member: Node, pop: bool) -> bool {
    let Some(call) = member
        .parent()
        .filter(|call| call.is("CallExpression") && call.node("callee") == Some(member))
    else {
        return false;
    };
    let arguments = call.list("arguments");
    if pop {
        return arguments.is_empty();
    }
    let index = arguments
        .first()
        .copied()
        .flatten()
        .filter(|index| index.is("UnaryExpression") && index.text("operator").as_deref() == Some("-"));
    index.is_some_and(|index| is_number(index.node("argument"), 1.0))
}

fn destructures_last(pattern: Node, limit: f64) -> bool {
    let elements = pattern.list("elements");
    pattern.is("ArrayPattern")
        && elements.len() as f64 == limit
        && elements
            .iter()
            .all(|element| element.is_some_and(|element| !element.is("RestElement")))
}

fn uses_last_part(scopes: &Scopes, node: Node, limit: f64) -> bool {
    if reads_last(node, limit) {
        return true;
    }
    let holder = node
        .parent()
        .filter(|holder| holder.is("VariableDeclarator") && holder.node("init") == Some(node));
    let Some(binding) = holder
        .and_then(|holder| holder.node("id"))
        .filter(|id| id.is("Identifier"))
    else {
        return false;
    };
    let Some(variable) = variable_of(scopes, binding) else {
        return false;
    };
    scopes
        .references(variable)
        .into_iter()
        .any(|reference| reads_last(reference.identifier, limit))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let found: Vec<(u32, u32)> = view
        .nodes()
        .filter(|node| {
            node.is("CallExpression") && limit_of(*node).is_some_and(|limit| uses_last_part(scopes, *node, limit))
        })
        .map(|node| (node.start(), node.end()))
        .collect();
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
