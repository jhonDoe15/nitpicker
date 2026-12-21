//! Rules about cutting text: splits on a separator, cuts at a length, limits counted in the wrong unit. Shared here:
//! `split-calls.mts` of the ESLint plugin (`splitCallOf`, `unchained`, `constantText`) and the scope text the rules
//! search for words that show the code already handles the hard case.
pub mod byte_count;
pub mod host_split;
pub mod line_split;
pub mod pair_split;
pub mod split_limit;
pub mod surrogate_cut;

use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::{is_function_node, resolve_constant};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::urls::values::string_value;
use oxc_span::Span;
use crate::typescript::rules::support::nodes::unwrap;

const ASSERTION_FORMS: &[&str] = &["TSAsExpression", "TSSatisfiesExpression", "TSNonNullExpression"];

/// A `text.split(separator)` call whose separator is a constant string.
pub struct SplitCall<'v> {
    pub call: Node<'v>,
    pub receiver: Node<'v>,
    pub separator: String,
    pub limited: bool,
}

/// `unchained`: the value under assertions, optional chains and `??` / `||` fallbacks.
pub fn unchained(node: Node) -> Node {
    let mut current = node;
    loop {
        let inner = unwrap(current, ASSERTION_FORMS);
        let next = if inner.is("ChainExpression") {
            inner.node("expression")
        } else if inner.is("LogicalExpression") && matches!(inner.text("operator").as_deref(), Some("??" | "||")) {
            inner.node("left")
        } else {
            return inner;
        };
        match next {
            Some(next) => current = next,
            None => return inner,
        }
    }
}

/// `nameOf(member.property)` for a member that is not computed.
pub fn plain_member<'v>(node: Node<'v>) -> Option<(Node<'v>, String)> {
    let property = node.node("property").filter(|_| node.is("MemberExpression") && !node.flag("computed"))?;
    let name = property.is("Identifier").then(|| property.name()).flatten()?;
    Some((node.node("object")?, name.into_owned()))
}

/// `splitCallOf`.
pub fn split_call_of<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Option<SplitCall<'v>> {
    let call = unchained(node);
    let callee = call.node("callee").filter(|_| call.is("CallExpression"))?;
    let (receiver, name) = plain_member(callee)?;
    if name != "split" {
        return None;
    }
    let arguments = call.list("arguments");
    let first = arguments.first().copied().flatten();
    let separator = string_value(first.and_then(|first| resolve_constant(scopes, Some(first))))?;
    (arguments.len() <= 2).then(|| SplitCall { call, receiver, separator, limited: arguments.len() > 1 })
}

/// `constantText`.
pub fn constant_text(scopes: &Scopes, node: Node) -> Option<String> {
    string_value(resolve_constant(scopes, Some(node)))
}

/// `sourceCode.getText(node)`.
pub fn source<'a>(context: &Context<'a, '_>, node: Node) -> &'a str {
    context.text(Span::new(node.start(), node.end()))
}

/// The text of the innermost function around the node, or of the whole file from its first token: typescript-estree
/// starts the program after leading comments and a hashbang.
pub fn scope_text<'a>(context: &Context<'a, '_>, node: Node) -> &'a str {
    let Some(scope) = node.ancestors().find(|ancestor| is_function_node(*ancestor) || ancestor.is("Program")) else { return "" };
    if !scope.is("Program") {
        return source(context, scope);
    }
    let start = scope.nodes("body").first().map_or(scope.end(), Node::start);
    context.text(Span::new(start, scope.end()))
}

/// Whether a literal's value is that number (`node.value === number`).
pub fn is_number(node: Option<Node>, number: f64) -> bool {
    node.is_some_and(|node| node.is("Literal") && node.get("value") == Value::Number(number) && node.get("bigint") == Value::Null)
}

/// Whether a literal's value is that string.
pub fn is_string(node: Option<Node>, text: &str) -> bool {
    node.is_some_and(|node| node.is("Literal") && matches!(node.get("value"), Value::Text(..)) && string_value(Some(node)).as_deref() == Some(text))
}

/// The `{ pattern, flags }` of a regular expression literal.
pub fn regex_of(node: Node) -> Option<Node> {
    match node.get("regex") {
        Value::Node(index) if node.is("Literal") => Some(node.view.at(index)),
        _ => None,
    }
}
