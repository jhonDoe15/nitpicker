//! `no-boolean-flag-parameter`: a boolean parameter that only steers a condition, on an exported function.
mod exported;
mod usage;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::{Node, Value};

const RULE: &str = "no-boolean-flag-parameter";

fn is_boolean_literal(node: Node) -> bool {
    node.is("Literal") && matches!(node.get("value"), Value::Bool(_))
}

fn unparenthesized(node: Node) -> Node {
    let mut node = node;
    while node.is("TSParenthesizedType") {
        match node.node("typeAnnotation") {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

/// The identifier of a parameter typed `boolean` or defaulted to a boolean literal without a type, and whether it is optional.
fn as_parameter(parameter: Node) -> Option<(Node, bool)> {
    let is_default = parameter.is("AssignmentPattern");
    let target = if is_default { parameter.node("left")? } else { parameter };
    if !target.is("Identifier") {
        return None;
    }
    let annotation = target.node("typeAnnotation");
    let annotated = annotation.and_then(|found| found.node("typeAnnotation")).is_some_and(|kind| unparenthesized(kind).is("TSBooleanKeyword"));
    let defaulted = is_default && parameter.node("right").is_some_and(is_boolean_literal);
    (annotated || (defaulted && annotation.is_none())).then(|| (target, target.flag("optional")))
}

pub fn no_boolean_flag_parameter(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found: Vec<(u32, u32, String)> = Vec::new();
    for node in view.nodes() {
        if !matches!(node.kind(), "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression") {
            continue;
        }
        let Some(owner) = exported::exported_function_name(node) else { continue };
        if exported::is_factory_name(&owner) {
            continue;
        }
        for parameter in node.nodes("params") {
            let Some((target, false)) = as_parameter(parameter) else { continue };
            let Some(symbol) = scopes.variable_named(target) else { continue };
            if usage::is_flag(scopes, symbol) {
                let name = target.name().unwrap_or_default();
                found.push((target.start(), target.end(), format!("{} is a boolean flag: `{owner}(x, true)` does not say what it switches. Split the function in two, one for each value of the flag, or take an options object (`{{ urgent: true }}`) or a union of string literals.", format!("`{name}`"))));
            }
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
