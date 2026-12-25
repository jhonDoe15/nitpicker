//! The parts of `repeated-runs.mts` the costly-form rules use beyond `repeated_runs`: how a name is used as a
//! receiver, the role of the code a node sits in, and the shape of a one-expression callback.
use crate::typescript::rules::repeated_runs::{
    Role as Called, callback_role, called_member, is_function, member_name, outer_of, some_node, unwrapped,
};
use crate::typescript::rules::support::scope::{Reference, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use oxc_semantic::SymbolId;

const SIGNATURES: &[&str] = &[
    "TSFunctionType",
    "TSConstructorType",
    "TSMethodSignature",
    "TSCallSignatureDeclaration",
    "TSConstructSignatureDeclaration",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Loop,
    Callback,
    Handler,
    Recursion,
}

/// `MethodUse`: a member read on a name, called or not.
pub struct MethodUse<'v> {
    pub name: Option<String>,
    pub call: Option<Node<'v>>,
    pub member: Option<Node<'v>>,
}

/// `methodCallOn`.
pub fn method_call_on(node: Node) -> Option<MethodUse> {
    let member = outer_of(node).parent().filter(|member| member.is("MemberExpression"))?;
    if unwrapped(member.node("object")?) != node {
        return None;
    }
    let name = member_name(member);
    let call = outer_of(member)
        .parent()
        .filter(|call| call.is("CallExpression") && called_member(*call) == Some(member));
    Some(match call {
        Some(call) => MethodUse {
            name,
            call: Some(call),
            member: None,
        },
        None => MethodUse {
            name,
            call: None,
            member: Some(member),
        },
    })
}

fn repeats_child(node: Node, child: Node) -> bool {
    match node.kind() {
        "ForOfStatement" | "ForInStatement" => node.node("body") == Some(child),
        "ForStatement" => node.node("init") != Some(child),
        "WhileStatement" | "DoWhileStatement" => true,
        _ => false,
    }
}

fn function_name(function: Node) -> Option<String> {
    if let Some(id) = function.node("id") {
        return id.name().map(|name| name.into_owned());
    }
    let declarator = outer_of(function)
        .parent()
        .filter(|declarator| declarator.is("VariableDeclarator"))?;
    declarator
        .node("id")
        .filter(|id| id.is("Identifier"))
        .and_then(|id| id.name())
        .map(|name| name.into_owned())
}

fn is_recursive(function: Node) -> bool {
    match (function_name(function), function.node("body")) {
        (Some(name), Some(body)) => references_name(body, &name),
        _ => false,
    }
}

fn is_handler_name(name: &str) -> bool {
    name.strip_prefix("on")
        .is_some_and(|rest| rest.starts_with(|first: char| first.is_ascii_uppercase()))
}

fn is_handler_value(function: Node) -> bool {
    let Some(parent) = outer_of(function).parent() else {
        return false;
    };
    let name = match parent.kind() {
        "JSXExpressionContainer" => parent
            .parent()
            .filter(|attribute| attribute.is("JSXAttribute"))
            .and_then(|attribute| attribute.node("name")),
        "Property" => parent.node("key").filter(|key| key.is("Identifier")),
        _ => None,
    };
    name.and_then(|name| name.name())
        .is_some_and(|name| is_handler_name(&name))
}

fn role_of(node: Node, child: Node, recursion: bool) -> Option<Role> {
    if repeats_child(node, child) {
        return Some(Role::Loop);
    }
    if !is_function(node) {
        return None;
    }
    if is_handler_value(node) {
        return Some(Role::Handler);
    }
    match callback_role(node) {
        Some(Called::Callback) => Some(Role::Callback),
        Some(Called::Handler) => Some(Role::Handler),
        None => (recursion && is_recursive(node)).then_some(Role::Recursion),
    }
}

/// `repeatedRole`: the role of the closest code around the node that repeats and does not hold the boundary.
pub fn repeated_role(node: Node, boundary: Node, recursion: bool) -> Option<Role> {
    let mut chain = vec![node];
    chain.extend(node.ancestors());
    let index = (1..chain.len()).find(|index| {
        !chain[*index].contains(boundary) && role_of(chain[*index], chain[index - 1], recursion).is_some()
    })?;
    role_of(chain[index], chain[index - 1], recursion)
}

/// `referencesName`.
pub fn references_name(node: Node, name: &str) -> bool {
    some_node(node, &mut |child| {
        child.is("Identifier") && child.name().as_deref() == Some(name)
    })
}

fn is_callback(node: Option<Node>) -> Option<Node> {
    node.filter(|node| node.is("ArrowFunctionExpression") || node.is("FunctionExpression"))
}

/// `returnedExpression`.
pub fn returned_expression(function: Option<Node>) -> Option<Node> {
    let function = is_callback(function)?;
    let body = function.node("body")?;
    if !body.is("BlockStatement") {
        return Some(body);
    }
    let statements = body.nodes("body");
    match statements.as_slice() {
        [only] if only.is("ReturnStatement") => only.node("argument"),
        _ => None,
    }
}

/// `singleParameter`: the name of the first parameter, when a plain one.
pub fn single_parameter(function: Option<Node>) -> Option<String> {
    let function = is_callback(function)?;
    let first = function
        .list("params")
        .first()
        .copied()
        .flatten()
        .filter(|parameter| parameter.is("Identifier"))?;
    first.name().map(|name| name.into_owned())
}

/// `equalitySides`.
pub fn equality_sides(expression: Option<Node>) -> Option<(Node, Node)> {
    let body = unwrapped(expression?);
    let equal = body.is("BinaryExpression") && matches!(body.text("operator").as_deref(), Some("===" | "=="));
    if equal {
        Some((body.node("left")?, body.node("right")?))
    } else {
        None
    }
}

/// `numberValue`.
pub fn number_value(node: Option<Node>) -> Option<f64> {
    let value = unwrapped(node?);
    let negated = value.is("UnaryExpression") && value.text("operator").as_deref() == Some("-");
    let literal = if negated {
        unwrapped(value.node("argument")?)
    } else {
        value
    };
    match literal.get("value") {
        Value::Number(number) if literal.is("Literal") => Some(if negated { -number } else { number }),
        _ => None,
    }
}

fn declares_parameter(signature: Node, name: &str) -> bool {
    signature.nodes("params").into_iter().any(|parameter| {
        let binding = if parameter.is("Identifier") {
            Some(parameter)
        } else {
            parameter.node("left").or_else(|| parameter.node("argument"))
        };
        binding.is_some_and(|binding| binding.is("Identifier") && binding.name().as_deref() == Some(name))
    })
}

fn shadowed_in_signature(identifier: Node) -> bool {
    let Some(name) = identifier.name() else { return false };
    identifier
        .ancestors()
        .any(|ancestor| SIGNATURES.contains(&ancestor.kind()) && declares_parameter(ancestor, &name))
}

/// `variable.references` as typescript-eslint lists them: with the parameter names of type predicates and the entities
/// of `import x = name`, which are reads, and without those that a parameter of a function type declares.
pub fn eslint_references<'v>(scopes: &Scopes<'_, 'v>, symbol: SymbolId) -> Vec<Reference<'v>> {
    scopes
        .references_with_types(symbol)
        .into_iter()
        .filter(|reference| {
            !(reference.as_type && !reference.read && !reference.write && shadowed_in_signature(reference.identifier))
        })
        .collect()
}
