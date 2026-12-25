//! `reference.writeExpr` of the ESLint scope manager: the expressions a variable is written from.
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

fn is_assignment_left(node: Node) -> bool {
    node.parent()
        .is_some_and(|parent| parent.is("AssignmentExpression") && parent.node("left") == Some(node))
}

fn pattern_step(current: Node) -> Option<(Node, Option<Node>)> {
    let parent = current.parent()?;
    match parent.kind() {
        "AssignmentPattern" if parent.node("left") == Some(current) => Some((parent, parent.node("right"))),
        "RestElement" if parent.node("argument") == Some(current) => Some((parent, None)),
        "ArrayPattern" => Some((parent, None)),
        "ObjectPattern" if current.is("RestElement") => Some((parent, None)),
        "TSParameterProperty" => Some((parent, None)),
        "TSAsExpression" | "TSNonNullExpression" | "TSTypeAssertion" if parent.node("expression") == Some(current) => {
            Some((parent, None))
        }
        "TSSatisfiesExpression" if parent.node("expression") == Some(current) && !is_assignment_left(parent) => {
            Some((parent, None))
        }
        "Property"
            if parent.node("value") == Some(current)
                || (parent.flag("shorthand") && parent.node("key") == Some(current)) =>
        {
            let object = parent.parent().filter(|object| object.is("ObjectPattern"))?;
            Some((object, None))
        }
        _ => None,
    }
}

fn root_write<'v>(root: Node<'v>) -> Option<Node<'v>> {
    let parent = root.parent()?;
    match parent.kind() {
        "VariableDeclarator" if parent.node("id") == Some(root) => {
            if let Some(init) = parent.node("init") {
                return Some(init);
            }
            let declaration = parent.parent()?;
            let looped = declaration.parent().filter(|looped| {
                matches!(looped.kind(), "ForInStatement" | "ForOfStatement") && looped.node("left") == Some(declaration)
            })?;
            looped.node("right")
        }
        "AssignmentExpression" | "ForInStatement" | "ForOfStatement" if parent.node("left") == Some(root) => {
            parent.node("right")
        }
        _ => None,
    }
}

/// The expressions written to a binding name: the defaults on the way up its pattern, outermost first, then the value
/// the whole pattern is assigned from.
pub fn pattern_writes<'v>(leaf: Node<'v>) -> Vec<Node<'v>> {
    let mut defaults = Vec::new();
    let mut root = leaf;
    while let Some((next, default)) = pattern_step(root) {
        defaults.extend(default);
        root = next;
    }
    defaults.reverse();
    defaults.extend(root_write(root));
    defaults
}

/// The `writeExpr` of every write reference of a variable, in source order.
pub fn write_exprs<'v>(scopes: &Scopes<'_, 'v>, symbol: SymbolId) -> Vec<Node<'v>> {
    let defs = scopes.defs(symbol);
    let names: Vec<Node> = defs.iter().map(|definition| definition.name).collect();
    let mut found: Vec<(u32, Vec<Node<'v>>)> = defs
        .iter()
        .filter(|definition| {
            matches!(
                definition.kind,
                DefKind::Variable | DefKind::Parameter | DefKind::CatchClause
            )
        })
        .map(|definition| (definition.name.start(), pattern_writes(definition.name)))
        .collect();
    for reference in scopes.references(symbol) {
        if reference.write && !names.contains(&reference.identifier) {
            found.push((reference.identifier.start(), pattern_writes(reference.identifier)));
        }
    }
    found.sort_by_key(|(start, _)| *start);
    found.into_iter().flat_map(|(_, written)| written).collect()
}
