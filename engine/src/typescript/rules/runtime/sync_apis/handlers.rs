//! `async-contexts.mts`, the request handler half: functions registered on a framework instance and Nest routes.
use super::families::{FRAMEWORK_MODULES, NEST_DECORATORS, ROUTE_METHODS};
use crate::typescript::rules::module_values::Bindings;
use crate::typescript::rules::runtime::function_values::function_of;
use crate::typescript::rules::security_values::{defs, member_name, unwrapped};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

fn chain_step(node: Node) -> Option<Node> {
    match node.kind() {
        "CallExpression" | "NewExpression" => node.node("callee"),
        "MemberExpression" => node.node("object"),
        "AwaitExpression" => node.node("argument"),
        "TSQualifiedName" => node.node("left"),
        _ => None,
    }
}

fn chain_root(node: Node) -> Option<Node> {
    let mut chain = vec![unwrapped(node)];
    let mut index = 0;
    while index < chain.len() {
        if let Some(step) = chain_step(chain[index]) {
            chain.push(unwrapped(step));
        }
        index += 1;
    }
    chain.last().copied().filter(|root| root.is("Identifier"))
}

fn root_name(node: Node) -> String {
    chain_root(node)
        .and_then(|root| root.name())
        .map(|name| name.into_owned())
        .unwrap_or_default()
}

fn declared_type(identifier: Node) -> Option<Node> {
    if !matches!(
        identifier.kind(),
        "Identifier" | "ObjectPattern" | "ArrayPattern" | "RestElement"
    ) {
        return None;
    }
    let annotation = identifier.node("typeAnnotation")?.node("typeAnnotation")?;
    annotation
        .node("typeName")
        .filter(|_| annotation.is("TSTypeReference"))
        .and_then(chain_root)
}

fn is_framework_instance(scopes: &Scopes, receiver: Node, names: &HashSet<String>) -> bool {
    let Some(root) = chain_root(receiver) else { return false };
    let definitions = defs(scopes, root);
    let Some(definition) = definitions.first() else {
        return false;
    };
    if definition.kind == DefKind::Variable
        && let Some(init) = definition.node.node("init")
    {
        return names.contains(&root_name(init));
    }
    definition.kind == DefKind::Parameter
        && names.contains(
            &declared_type(definition.name)
                .and_then(|root| root.name())
                .map(|name| name.into_owned())
                .unwrap_or_default(),
        )
}

fn is_route_call(scopes: &Scopes, call: Node, names: &HashSet<String>) -> bool {
    let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    member_name(callee).is_some_and(|name| ROUTE_METHODS.contains(&name.as_str()))
        && callee
            .node("object")
            .is_some_and(|object| is_framework_instance(scopes, object, names))
}

/// `routeHandlers`: the functions passed to the route methods of framework instances, as indexes of their nodes.
pub fn route_handlers<'v>(scopes: &Scopes<'_, 'v>, calls: &[Node<'v>], names: &HashSet<String>) -> HashSet<u32> {
    let mut handlers = HashSet::new();
    if names.is_empty() {
        return handlers;
    }
    for call in calls.iter().filter(|call| is_route_call(scopes, **call, names)) {
        for argument in call.list("arguments").into_iter().flatten() {
            handlers.extend(function_of(scopes, argument).map(|handler| handler.index));
        }
    }
    handlers
}

/// `frameworkNames`: the names a file binds to the web frameworks.
pub fn framework_names(program: Node, bindings: &Bindings) -> HashSet<String> {
    let mut names: HashSet<String> = bindings
        .named
        .keys()
        .chain(bindings.namespaces.iter())
        .cloned()
        .collect();
    for statement in program.nodes("body") {
        let from_framework = statement.is("ImportDeclaration")
            && statement
                .node("source")
                .and_then(|source| source.text("value"))
                .is_some_and(|value| FRAMEWORK_MODULES.contains(&value.as_ref()));
        if from_framework {
            names.extend(
                statement
                    .nodes("specifiers")
                    .into_iter()
                    .filter_map(|specifier| specifier.node("local")?.name().map(|name| name.into_owned())),
            );
        }
    }
    names
}

fn decorator_name(decorator: Node) -> Option<String> {
    let expression = decorator.node("expression")?;
    let callee = if expression.is("CallExpression") {
        expression.node("callee")?
    } else {
        expression
    };
    callee
        .is("Identifier")
        .then(|| callee.name().map(|name| name.into_owned()))
        .flatten()
}

/// `isNestHandler`: a method decorated with one of the route decorators of `@nestjs/common`.
pub fn is_nest_handler(function: Node, nest_bindings: &Bindings) -> bool {
    let Some(method) = function
        .parent()
        .filter(|method| method.is("MethodDefinition") && method.node("value") == Some(function))
    else {
        return false;
    };
    method.nodes("decorators").into_iter().any(|decorator| {
        decorator_name(decorator)
            .and_then(|name| nest_bindings.named.get(&name))
            .is_some_and(|imported| NEST_DECORATORS.contains(&imported.as_str()))
    })
}
