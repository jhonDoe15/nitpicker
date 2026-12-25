//! `cache-bindings.mts` (second half): the writes that clear a cached target when the attempt rejects.
use super::bindings::{CacheBinding, is_binding};
use crate::typescript::rules::runtime::lifecycles::close::function_name;
use crate::typescript::rules::runtime::lifecycles::scopes::is_function;
use crate::typescript::rules::support::nodes::unwrap_expression;
use crate::typescript::rules::support::view::{Node, Value};

const HANDLER_METHODS: [&str; 3] = ["catch", "then", "finally"];
const EQUALITY: [&str; 4] = ["===", "!==", "==", "!="];

fn is_clear_value(value: Node) -> bool {
    let inner = unwrap_expression(value);
    let null = inner.is("Literal") && inner.get("value") == Value::Null && inner.text("raw").as_deref() == Some("null");
    (inner.is("Identifier") && inner.name().as_deref() == Some("undefined"))
        || null
        || (inner.is("UnaryExpression") && inner.text("operator").as_deref() == Some("void"))
}

fn is_handler_function(ancestor: Node) -> bool {
    let Some(parent) = ancestor.parent().filter(|parent| parent.is("CallExpression")) else {
        return false;
    };
    let callee = parent.node("callee").filter(|callee| callee.is("MemberExpression"));
    let property = callee
        .and_then(|callee| callee.node("property"))
        .and_then(|property| property.name());
    is_function(ancestor) && HANDLER_METHODS.contains(&property.as_deref().unwrap_or(""))
}

fn is_rejection_step(ancestor: Node) -> bool {
    let finalizer = ancestor.is("BlockStatement")
        && ancestor
            .parent()
            .is_some_and(|parent| parent.is("TryStatement") && parent.node("finalizer") == Some(ancestor));
    ancestor.is("CatchClause") || finalizer || is_handler_function(ancestor)
}

/// `isOnRejectionPath`: the node is in a `catch`, a `finally` or a callback of `catch`, `then` or `finally`.
pub fn is_on_rejection_path(node: Node) -> bool {
    node.ancestors().any(is_rejection_step)
}

fn is_rejection_path(node: Node, function: Node) -> bool {
    node.ancestors()
        .take_while(|ancestor| *ancestor != function)
        .any(is_rejection_step)
}

fn clears_in<'v>(source: &str, root: Node<'v>, binding: &CacheBinding) -> Vec<Node<'v>> {
    root.descendants()
        .into_iter()
        .filter(|node| {
            node.is("AssignmentExpression")
                && node.text("operator").as_deref() == Some("=")
                && node.node("left").is_some_and(|left| is_binding(source, left, binding))
                && node.node("right").is_some_and(is_clear_value)
        })
        .collect()
}

fn callee_name(call: Node) -> Option<String> {
    let callee = unwrap_expression(call.node("callee")?);
    if callee.is("Identifier") {
        return callee.name().map(|name| name.into_owned());
    }
    let plain = callee.is("MemberExpression") && !callee.flag("computed");
    plain
        .then(|| callee.node("property")?.name().map(|name| name.into_owned()))
        .flatten()
}

fn helper_clears<'v>(source: &str, function: Node<'v>, binding: &CacheBinding) -> Vec<Node<'v>> {
    let owner = function
        .ancestors()
        .find(|ancestor| ancestor.is("ClassBody") || is_function(*ancestor) || ancestor.is("Program"));
    let (Some(owner), Some(body)) = (owner, function.node("body")) else {
        return Vec::new();
    };
    let names: Vec<Option<String>> = body
        .descendants()
        .into_iter()
        .filter(|node| node.is("CallExpression") && is_rejection_path(*node, function))
        .map(callee_name)
        .collect();
    owner
        .descendants()
        .into_iter()
        .filter(|node| is_function(*node) && *node != function && names.contains(&function_name(*node)))
        .filter_map(|helper| helper.node("body"))
        .flat_map(|body| clears_in(source, body, binding))
        .collect()
}

/// `rejectionClears`: the clears on a rejection path of the function, then those of the helpers it calls there.
pub fn rejection_clears<'v>(source: &str, function: Node<'v>, binding: &CacheBinding) -> Vec<Node<'v>> {
    let own = function
        .node("body")
        .map(|body| clears_in(source, body, binding))
        .unwrap_or_default();
    let mut found: Vec<Node<'v>> = own
        .into_iter()
        .filter(|node| is_rejection_path(*node, function))
        .collect();
    found.extend(helper_clears(source, function, binding));
    found
}

/// `checksIdentity`: the handler around a clear compares the cached target.
pub fn checks_identity(source: &str, clear: Node, binding: &CacheBinding) -> bool {
    let handler = clear
        .ancestors()
        .find(|ancestor| ancestor.is("CatchClause") || is_function(*ancestor));
    handler.is_some_and(|handler| {
        handler.descendants().into_iter().any(|node| {
            let compares =
                node.is("BinaryExpression") && EQUALITY.contains(&node.text("operator").as_deref().unwrap_or(""));
            let side = |key: &str| node.node(key).is_some_and(|side| is_binding(source, side, binding));
            compares && (side("left") || side("right"))
        })
    })
}
