//! `reference.writeExpr` of the references to a variable, derived from the tree.
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

fn is_assignment_target(node: Node) -> bool {
    node.parent().is_some_and(|parent| {
        (parent.is("AssignmentExpression") && parent.node("left") == Some(node)) || parent.is("UpdateExpression")
    })
}

fn pattern_writes<'v>(name: Node<'v>, found: &mut Vec<Node<'v>>) {
    let mut current = name;
    while let Some(parent) = current.parent() {
        match parent.kind() {
            "ArrayPattern" | "ObjectPattern" | "RestElement" => {}
            "Property"
                if parent.node("value") == Some(current)
                    && parent.parent().is_some_and(|holder| holder.is("ObjectPattern")) => {}
            "AssignmentPattern" if parent.node("left") == Some(current) => found.extend(parent.node("right")),
            "TSAsExpression" | "TSNonNullExpression" | "TSTypeAssertion" if current == name => {}
            "TSSatisfiesExpression" if current == name && !is_assignment_target(parent) => {}
            _ => break,
        }
        current = parent;
    }
    let Some(holder) = current.parent() else { return };
    match holder.kind() {
        "VariableDeclarator" if holder.node("id") == Some(current) => {
            if let Some(init) = holder.node("init") {
                found.push(init);
            } else {
                let declaration = holder.parent();
                let statement = declaration.and_then(|declaration| declaration.parent());
                if let Some(statement) = statement.filter(|statement| {
                    matches!(statement.kind(), "ForInStatement" | "ForOfStatement")
                        && statement.node("left") == declaration
                }) {
                    found.extend(statement.node("right"));
                }
            }
        }
        "AssignmentExpression" | "ForInStatement" | "ForOfStatement" if holder.node("left") == Some(current) => {
            found.extend(holder.node("right"));
        }
        _ => {}
    }
}

/// The `writeExpr` of every write reference to the variable `identifier` names.
pub fn write_expressions<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> Vec<Node<'v>> {
    let mut found = Vec::new();
    let Some(symbol) = variable_of(scopes, identifier) else {
        return found;
    };
    for definition in scopes.defs(symbol) {
        pattern_writes(definition.name, &mut found);
    }
    for reference in scopes
        .references(symbol)
        .into_iter()
        .filter(|reference| reference.write)
    {
        pattern_writes(reference.identifier, &mut found);
    }
    let mut seen = Vec::new();
    found.retain(|node| {
        let key = (node.start(), node.end(), node.kind());
        let fresh = !seen.contains(&key);
        seen.push(key);
        fresh
    });
    found
}

/// `resolveConstant` of `analysis/constant-resolution.mts`, which looks names up along the scope chain.
pub fn resolve_constant<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Node<'v> {
    crate::typescript::rules::security_values::resolve_constant(scopes, Some(node)).unwrap_or(node)
}
