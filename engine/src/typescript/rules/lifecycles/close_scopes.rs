use crate::typescript::rules::support::nodes::{is_function, key_name, name_of, unwrap_expression};
use crate::typescript::rules::support::view::Node;

const CLOSE_NAMES: [&str; 11] = [
    "close",
    "dispose",
    "destroy",
    "shutdown",
    "stop",
    "teardown",
    "disconnect",
    "end",
    "onModuleDestroy",
    "onApplicationShutdown",
    "beforeApplicationShutdown",
];

pub fn function_name(function: Node) -> Option<String> {
    if let Some(id) = function.node("id") {
        return name_of(Some(id));
    }
    let parent = function.parent()?;
    match parent.kind() {
        "MethodDefinition" | "Property" | "PropertyDefinition" => (parent.node("value") == Some(function))
            .then(|| {
                parent
                    .node("key")
                    .and_then(|key| key_name(key, parent.flag("computed")))
            })
            .flatten(),
        "VariableDeclarator" if parent.node("init") == Some(function) => name_of(parent.node("id")),
        "AssignmentExpression" if parent.node("right") == Some(function) => {
            let left = parent.node("left")?;
            name_of(Some(left)).or_else(|| {
                left.is("MemberExpression")
                    .then(|| name_of(left.node("property")))
                    .flatten()
            })
        }
        _ => None,
    }
}

pub fn is_close_name(name: Option<&str>) -> bool {
    name.is_some_and(|name| CLOSE_NAMES.contains(&name))
}

pub fn container_of(function: Node) -> Option<Node> {
    let parent = function.parent()?;
    if matches!(parent.kind(), "MethodDefinition" | "PropertyDefinition") {
        return parent.parent();
    }
    function
        .ancestors()
        .find(|ancestor| is_function(*ancestor) || matches!(ancestor.kind(), "ClassBody" | "Program"))
}

pub fn closers_of(container: Node) -> Vec<Node> {
    let roots = if container.is("Program") {
        container.nodes("body")
    } else {
        vec![container]
    };
    roots
        .into_iter()
        .flat_map(|root| root.descendants())
        .filter(|node| {
            is_function(*node)
                && is_close_name(function_name(*node).as_deref())
                && container_of(*node) == Some(container)
        })
        .collect()
}

pub fn root_identifier(expression: Node) -> Option<Node> {
    let mut current = unwrap_expression(expression);
    loop {
        let inner = unwrap_expression(current);
        match inner.is("MemberExpression").then(|| inner.node("object")).flatten() {
            Some(object) => current = object,
            None => break,
        }
    }
    Some(unwrap_expression(current)).filter(|node| node.is("Identifier"))
}

pub fn root_name(expression: Option<Node>) -> Option<String> {
    name_of(expression.and_then(root_identifier))
}
