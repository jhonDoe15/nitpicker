//! Whether a scope between an identifier and the program binds its name again, through any binding form.
use crate::typescript::rules::support::view::Node;

fn binds(pattern: Option<Node>, name: &str) -> bool {
    let Some(pattern) = pattern else { return false };
    match pattern.kind() {
        "Identifier" => pattern.name().is_some_and(|found| found == name),
        "ObjectPattern" => pattern
            .nodes("properties")
            .into_iter()
            .any(|property| binds(property.node("value").or_else(|| property.node("argument")), name)),
        "ArrayPattern" => pattern.list("elements").into_iter().any(|element| binds(element, name)),
        "AssignmentPattern" => binds(pattern.node("left"), name),
        "RestElement" => binds(pattern.node("argument"), name),
        "TSParameterProperty" => binds(pattern.node("parameter"), name),
        "VariableDeclaration" => pattern
            .nodes("declarations")
            .into_iter()
            .any(|entry| binds(entry.node("id"), name)),
        _ => false,
    }
}

fn scope_binds(scope: Node, name: &str) -> bool {
    match scope.kind() {
        "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression" => scope
            .nodes("params")
            .into_iter()
            .any(|parameter| binds(Some(parameter), name)),
        "CatchClause" => binds(scope.node("param"), name),
        "ForStatement" => binds(scope.node("init"), name),
        "ForInStatement" | "ForOfStatement" => binds(scope.node("left"), name),
        "BlockStatement" | "StaticBlock" => scope
            .nodes("body")
            .into_iter()
            .any(|statement| binds(Some(statement), name)),
        "SwitchStatement" => scope
            .nodes("cases")
            .into_iter()
            .flat_map(|case| case.nodes("consequent"))
            .any(|statement| binds(Some(statement), name)),
        _ => false,
    }
}

pub fn is_rebound(identifier: Node) -> bool {
    let Some(name) = identifier.name() else { return false };
    identifier.ancestors().any(|scope| scope_binds(scope, &name))
}
