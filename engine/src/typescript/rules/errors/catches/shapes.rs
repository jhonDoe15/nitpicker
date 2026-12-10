use super::super::caught_variables::declared;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const LOG_METHODS: [&str; 7] = ["trace", "debug", "info", "warn", "error", "fatal", "log"];
const BOUNDARIES: [&str; 5] = ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression", "ClassDeclaration", "ClassExpression"];
const TYPE_WRAPPERS: [&str; 4] = ["TSAsExpression", "TSNonNullExpression", "TSSatisfiesExpression", "ChainExpression"];

pub fn in_catch_scope(node: Node, handler: Node) -> bool {
    for ancestor in node.ancestors() {
        if ancestor == handler {
            return true;
        }
        if BOUNDARIES.contains(&ancestor.kind()) {
            return false;
        }
    }
    false
}

pub fn unwrap(node: Node) -> Node {
    let mut current = node;
    while TYPE_WRAPPERS.contains(&current.kind()) {
        match current.node("expression") {
            Some(inner) => current = inner,
            None => break,
        }
    }
    current
}

pub fn property_name(callee: Node) -> Option<String> {
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    (!callee.flag("computed")).then(|| property.name().map(|name| name.to_string())).flatten()
}

fn is_named(node: Option<Node>, name: &str) -> bool {
    node.is_some_and(|node| node.is("Identifier") && node.name().as_deref() == Some(name))
}

pub fn last_name(node: Node) -> Option<String> {
    let mut value = unwrap(node);
    while value.is("CallExpression") {
        value = unwrap(value.node("callee")?);
    }
    if value.is("Identifier") {
        return value.name().map(|name| name.to_string());
    }
    if value.is("MemberExpression") { property_name(value) } else { None }
}

fn is_logger(receiver: Node) -> bool {
    last_name(receiver).map(|name| name.to_lowercase()).is_some_and(|name| name == "console" || name.contains("log"))
}

pub fn log_level(call: Node) -> Option<String> {
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let name = property_name(callee)?;
    let receiver = callee.node("object")?;
    let console = last_name(receiver).as_deref() == Some("console");
    (console || (LOG_METHODS.contains(&name.as_str()) && is_logger(receiver))).then_some(name)
}

fn formatter_result(parent: Option<Node>, child: Node) -> bool {
    let Some(parent) = parent else { return false };
    match parent.kind() {
        "TemplateLiteral" => true,
        "CallExpression" => is_named(parent.node("callee"), "String") && parent.nodes("arguments").contains(&child),
        _ => false,
    }
}

fn is_voided(node: Node) -> bool {
    node.parent().is_some_and(|parent| parent.is("ExpressionStatement") || (parent.is("UnaryExpression") && parent.text("operator").as_deref() == Some("void")))
}

fn value_root(reference: Node) -> Node {
    let mut current = reference;
    while let Some(parent) = current.parent() {
        let through = TYPE_WRAPPERS.contains(&parent.kind()) || (parent.is("MemberExpression") && parent.node("object") == Some(current));
        if !through {
            break;
        }
        current = parent;
    }
    current
}

fn inside_log_arguments(root: Node, handler: Node) -> bool {
    let mut child = root;
    while let Some(ancestor) = child.parent() {
        if ancestor == handler {
            return false;
        }
        if ancestor.is("CallExpression") && log_level(ancestor).is_some() && ancestor.nodes("arguments").contains(&child) {
            return true;
        }
        child = ancestor;
    }
    false
}

pub fn is_use(reference: Node, handler: Node) -> bool {
    let mut root = value_root(reference);
    while let Some(parent) = root.parent().filter(|parent| formatter_result(Some(*parent), root)) {
        root = value_root(parent);
    }
    !(is_voided(root) || inside_log_arguments(root, handler))
}

pub fn caught_references<'s>(scopes: &Scopes<'_, 's>, handler: Node<'s>) -> Vec<Node<'s>> {
    let Some(param) = handler.node("param") else { return Vec::new() };
    declared(scopes, param, handler)
        .into_iter()
        .flat_map(|symbol| scopes.references(symbol))
        .map(|reference| reference.identifier)
        .collect()
}
