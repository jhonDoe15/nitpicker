//! `fixed-sources.mts`: whether a scanned collection is set up once and never changed afterwards.
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::scope::{DefKind, ScopeKind, Scopes};
use crate::typescript::rules::support::view::Node;

const MUTATORS: &[&str] = &[
    "push",
    "pop",
    "shift",
    "unshift",
    "splice",
    "sort",
    "reverse",
    "fill",
    "copyWithin",
    "set",
    "add",
    "delete",
    "clear",
];
const VIEWS: &[&str] = &["values", "keys", "entries"];

fn written_out(value: Option<Node>) -> bool {
    let Some(value) = value else { return false };
    if value.is("ArrayExpression") || value.is("ObjectExpression") {
        return true;
    }
    value.is("NewExpression")
        && value
            .list("arguments")
            .first()
            .copied()
            .flatten()
            .is_some_and(|first| first.is("ArrayExpression"))
}

fn unwrapped(node: Node) -> Option<Node> {
    let inner = if node.is("ArrayExpression") {
        node.list("elements").first().copied().flatten()
    } else {
        Some(node)
    };
    match inner {
        Some(inner) if inner.is("SpreadElement") => inner.node("argument"),
        other => other,
    }
}

fn view_target(node: Option<Node>) -> Option<Node> {
    let call = node.filter(|call| call.is("CallExpression") && call.list("arguments").is_empty())?;
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let name = name_of(callee.node("property")).unwrap_or_else(|| "undefined".to_string());
    if VIEWS.contains(&name.as_str()) {
        callee.node("object")
    } else {
        None
    }
}

fn without_view(node: Node) -> Node {
    let spread = unwrapped(node);
    view_target(spread).or(spread).unwrap_or(node)
}

fn handed_on(access: Node) -> bool {
    let Some(parent) = access.parent() else { return false };
    match parent.kind() {
        "CallExpression" => parent.nodes("arguments").contains(&access),
        "VariableDeclarator" => parent.node("init") == Some(access),
        _ => parent.is("AssignmentExpression") && parent.node("right") == Some(access),
    }
}

fn writes_target(outer: Node, target: Node) -> bool {
    (outer.is("AssignmentExpression") && outer.node("left") == Some(target))
        || (outer.is("UpdateExpression") && outer.node("argument") == Some(target))
        || (outer.is("UnaryExpression") && outer.text("operator").as_deref() == Some("delete"))
}

fn element_written(access: Node) -> bool {
    let Some(parent) = access.parent() else { return false };
    parent.is("MemberExpression")
        && parent.node("object") == Some(access)
        && parent.parent().is_some_and(|outer| writes_target(outer, parent))
}

fn assigned_to(access: Node) -> bool {
    access
        .parent()
        .is_some_and(|parent| parent.is("AssignmentExpression") && parent.node("left") == Some(access))
}

fn mutating_call(access: Node) -> bool {
    let Some(parent) = access.parent() else { return false };
    parent.is("MemberExpression")
        && parent.node("object") == Some(access)
        && MUTATORS.contains(
            &name_of(parent.node("property"))
                .unwrap_or_else(|| "undefined".to_string())
                .as_str(),
        )
        && parent.parent().is_some_and(|outer| outer.is("CallExpression"))
}

/// `changes`: the node is assigned, handed on, has an element written or is changed by a method.
pub fn changes(access: Node) -> bool {
    assigned_to(access) || handed_on(access) || element_written(access) || mutating_call(access)
}

fn in_constructor(node: Node) -> bool {
    node.ancestors()
        .any(|ancestor| ancestor.is("MethodDefinition") && ancestor.text("kind").as_deref() == Some("constructor"))
}

fn fixed_field(member: Node) -> bool {
    let name = name_of(member.node("property"));
    let Some(owner) = member.ancestors().find(|ancestor| ancestor.is("ClassBody")) else {
        return false;
    };
    let declared = owner
        .nodes("body")
        .into_iter()
        .find(|element| element.is("PropertyDefinition") && name_of(element.node("key")) == name);
    let Some(declared) = declared else { return false };
    if written_out(declared.node("value")) {
        return false;
    }
    !owner.subtree().any(|node| {
        node.is("MemberExpression")
            && node.node("object").is_some_and(|object| object.is("ThisExpression"))
            && name_of(node.node("property")) == name
            && changes(node)
            && !in_constructor(node)
    })
}

fn fixed_module_value(scopes: &Scopes, node: Node) -> bool {
    let Some(symbol) = variable_of(scopes, node) else {
        return false;
    };
    let defs = scopes.defs(symbol);
    let [definition] = defs.as_slice() else { return false };
    let declaration = definition.node.parent();
    let declared = definition.kind == DefKind::Variable
        && definition.node.is("VariableDeclarator")
        && declaration.is_some_and(|declaration| {
            declaration.is("VariableDeclaration") && declaration.text("kind").as_deref() == Some("const")
        });
    if !declared
        || !scopes
            .scope_of(symbol)
            .is_some_and(|(kind, _)| matches!(kind, ScopeKind::Module | ScopeKind::Global))
    {
        return false;
    }
    let exported = declaration
        .and_then(|declaration| declaration.parent())
        .is_some_and(|outer| outer.is("ExportNamedDeclaration"));
    !exported
        && !written_out(definition.node.node("init"))
        && !scopes
            .references(symbol)
            .iter()
            .any(|reference| changes(reference.identifier))
}

/// `fixedSource`.
pub fn fixed_source(scopes: &Scopes, scanned: Node) -> bool {
    let source = without_view(scanned);
    if source.is("Identifier") {
        return fixed_module_value(scopes, source);
    }
    source.is("MemberExpression")
        && source.node("object").is_some_and(|object| object.is("ThisExpression"))
        && fixed_field(source)
}
