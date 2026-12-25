//! The `writeExpr` of each write typescript-eslint's scope manager makes for a name: one per default value around it
//! in a pattern (`referencingDefaultValue`), outermost first, then the write of the whole pattern.
use crate::typescript::rules::support::view::Node;

const WRAPPERS: [&str; 3] = ["TSNonNullExpression", "TSAsExpression", "TSTypeAssertion"];

/// The pattern a name is written through: its outermost pattern node, the node that holds it, and the default
/// values around the name, outermost first.
fn pattern_root(name: Node) -> (Node, Option<Node>, Vec<Node>) {
    let mut child = name;
    let mut defaults = Vec::new();
    for parent in name.ancestors() {
        let inside = match parent.kind() {
            "AssignmentPattern" => parent.node("left") == Some(child),
            "Property" => {
                parent.node("value") == Some(child) && parent.parent().is_some_and(|object| object.is("ObjectPattern"))
            }
            "RestElement" => parent.node("argument") == Some(child),
            "TSParameterProperty" => parent.node("parameter") == Some(child),
            "ObjectPattern" | "ArrayPattern" => true,
            _ => false,
        };
        if !inside {
            defaults.reverse();
            return (child, Some(parent), defaults);
        }
        if parent.is("AssignmentPattern") {
            defaults.extend(parent.node("right"));
        }
        child = parent;
    }
    defaults.reverse();
    (child, None, defaults)
}

/// The writes of a declared name: a variable's, a parameter's or a catch parameter's.
pub fn binding_writes(name: Node) -> Vec<Node> {
    let (root, holder, mut writes) = pattern_root(name);
    let Some(holder) = holder.filter(|holder| holder.is("VariableDeclarator") && holder.node("id") == Some(root))
    else {
        return writes;
    };
    let declaration = holder.parent();
    let looped = declaration.and_then(|declaration| {
        declaration
            .parent()
            .filter(|statement| statement.node("left") == Some(declaration))
    });
    match (holder.node("init"), looped) {
        (Some(init), _) => writes.push(init),
        (None, Some(statement)) if matches!(statement.kind(), "ForInStatement" | "ForOfStatement") => {
            writes.extend(statement.node("right"));
        }
        _ => {}
    }
    writes
}

/// The writes of a reference oxc marks as a write: through a pattern of an assignment or a for-in or for-of head,
/// or the whole target of a compound assignment. An update writes with no expression.
pub fn reference_writes(identifier: Node) -> Vec<Node> {
    let wrapped = identifier
        .parent()
        .filter(|wrapper| WRAPPERS.contains(&wrapper.kind()) && wrapper.node("expression") == Some(identifier));
    let target = wrapped.filter(|wrapper| {
        wrapper
            .parent()
            .is_some_and(|parent| parent.is("AssignmentExpression") && parent.node("left") == Some(*wrapper))
    });
    let (root, holder, defaults) = match target {
        Some(wrapper) => (wrapper, wrapper.parent(), Vec::new()),
        None => pattern_root(identifier),
    };
    let Some(holder) = holder.filter(|holder| holder.node("left") == Some(root)) else {
        return Vec::new();
    };
    let plain = holder.text("operator").as_deref() == Some("=");
    let mut writes = Vec::new();
    match holder.kind() {
        "AssignmentExpression" if plain => {
            writes = defaults;
            writes.extend(holder.node("right"));
        }
        "AssignmentExpression" if root == identifier || target.is_some() => writes.extend(holder.node("right")),
        "ForInStatement" | "ForOfStatement" => {
            writes = defaults;
            writes.extend(holder.node("right"));
        }
        _ => {}
    }
    writes
}

/// The `writeExpr` the reference map keeps: the identifier's last write.
pub fn last_write<'v>(writes: &[Node<'v>]) -> Option<Node<'v>> {
    writes.last().copied()
}
