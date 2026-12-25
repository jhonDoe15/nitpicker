//! Ported from `keyed/makers.mts`: whether what holds a map lives longer than one call.
use crate::typescript::rules::lifecycles::close_scopes::{function_name, is_function, name_of, unwrap_expression};
use crate::typescript::rules::runtime::lifecycles::scopes::is_hook_name;
use crate::typescript::rules::runtime::walk::without_nested;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const NESTED: &[&str] = &["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression", "ClassBody"];
const ONE_OPERATION: &[&str] = &["abortSignal", "context", "ctx", "deadline", "req", "request", "signal", "transaction", "trx", "tx"];

pub fn own_nodes(root: Node) -> Vec<Node> {
    without_nested(root, NESTED)
}

/// `staticMethod`: the name and the receiver of a method call.
pub fn static_method(call: Node) -> Option<(String, Node)> {
    let callee = call.node("callee").filter(|callee| call.is("CallExpression") && callee.is("MemberExpression") && !callee.flag("computed"))?;
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    Some((name_of(Some(property))?, callee.node("object")?))
}

pub fn returned_from(function: Node) -> Vec<Node> {
    let Some(body) = function.node("body") else { return Vec::new() };
    if !body.is("BlockStatement") {
        return vec![unwrap_expression(body)];
    }
    let returns = own_nodes(body).into_iter().filter(|node| node.is("ReturnStatement"));
    returns.filter_map(|node| node.node("argument")).map(unwrap_expression).collect()
}

fn hands_out(value: Node, function: Node) -> bool {
    match value.kind() {
        "Identifier" => name_of(Some(value)) == function_name(function),
        "ObjectExpression" => value
            .nodes("properties")
            .into_iter()
            .any(|property| property.is("Property") && property.node("value").is_some_and(|value| hands_out(value, function))),
        _ => value == function,
    }
}

fn function_binding(function: Node) -> Option<Node> {
    if matches!(function.kind(), "FunctionDeclaration" | "ClassDeclaration") {
        return function.node("id");
    }
    function.parent().filter(|parent| parent.is("VariableDeclarator"))?.node("id").filter(|id| id.is("Identifier"))
}

fn is_made_in_calls(scopes: &Scopes, maker: Node) -> bool {
    let Some(variable) = function_binding(maker).and_then(|name| scopes.variable_named(name)) else { return false };
    scopes.references(variable).into_iter().any(|reference| {
        let call = reference
            .identifier
            .parent()
            .filter(|parent| matches!(parent.kind(), "CallExpression" | "NewExpression") && parent.node("callee") == Some(reference.identifier));
        call.is_some_and(|call| call.ancestors().any(is_function))
    })
}

fn serves_one_operation(maker: Option<Node>) -> bool {
    maker.map(|maker| maker.nodes("params")).unwrap_or_default().into_iter().any(|parameter| {
        let named = parameter.node("parameter").filter(|_| parameter.is("TSParameterProperty")).unwrap_or(parameter);
        name_of(Some(named)).is_some_and(|name| ONE_OPERATION.contains(&name.as_str()))
    })
}

fn constructor_of(body: Node) -> Option<Node> {
    let members = body.nodes("body").into_iter().filter(|member| member.is("MethodDefinition"));
    members.filter(|member| member.text("kind").as_deref() == Some("constructor")).filter_map(|member| member.node("value")).find(|made| is_function(*made))
}

pub fn outlives_its_maker(scopes: &Scopes, at: Node, container: Node) -> bool {
    if container.is("ClassBody") {
        let made_in_calls = container.parent().is_some_and(|class| is_made_in_calls(scopes, class));
        return !made_in_calls && !serves_one_operation(constructor_of(container));
    }
    if !is_function(container) {
        return container.is("Program");
    }
    let around: Vec<Node> = at.ancestors().filter(|ancestor| is_function(*ancestor)).collect();
    let [.., handed, outermost] = around.as_slice() else { return false };
    *outermost == container
        && !is_hook_name(name_of(function_binding(container)).as_deref())
        && returned_from(container).into_iter().any(|value| hands_out(value, *handed))
        && !serves_one_operation(Some(container))
        && !is_made_in_calls(scopes, container)
}
