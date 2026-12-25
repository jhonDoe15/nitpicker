//! `positional-reads.mts`: the lists a loop or callback reads by its index, and counted loops over a length.
use super::filled::starts_empty;
use super::filtered::is_fixed_table;
use crate::typescript::rules::repeated_runs::invariance::is_plain_path;
use crate::typescript::rules::repeated_work::{code_nodes, first_def, path_root, plain, text_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

fn is_outer_partner(scopes: &Scopes, read: Node, object: Node, area: Node) -> bool {
    let root = path_root(object);
    let definition = if root.is("Identifier") {
        first_def(scopes, root)
    } else {
        None
    };
    let written = read
        .parent()
        .is_some_and(|parent| parent.is("AssignmentExpression") && parent.node("left") == Some(read));
    !written
        && (starts_empty(scopes, object) || !is_fixed_table(scopes, object))
        && definition.is_none_or(|definition| !area.contains(definition.name))
}

/// `indexedLists`: the outer lists read at the index within the area, one per text, in the order first read.
pub fn indexed_lists<'s>(scopes: &Scopes<'_, 's>, text: &str, index: &str, area: Node<'s>) -> Vec<Node<'s>> {
    let mut found: Vec<(&str, Node)> = Vec::new();
    for node in code_nodes(area) {
        let Some(object) = node
            .node("object")
            .filter(|_| node.is("MemberExpression") && node.flag("computed"))
        else {
            continue;
        };
        let indexed = node
            .node("property")
            .is_some_and(|property| property.is("Identifier") && property.name().as_deref() == Some(index));
        if indexed && is_plain_path(object) && is_outer_partner(scopes, node, object, area) {
            let key = text_of(text, plain(object));
            match found.iter_mut().find(|(known, _)| *known == key) {
                Some(entry) => entry.1 = object,
                None => found.push((key, object)),
            }
        }
    }
    found.into_iter().map(|(_, node)| node).collect()
}

fn length_owner(node: Node) -> Option<Node> {
    let property = node
        .node("property")
        .filter(|property| node.is("MemberExpression") && property.is("Identifier"))?;
    let named = if node.flag("computed") { None } else { property.name() };
    if named.as_deref() == Some("length") {
        node.node("object")
    } else {
        None
    }
}

/// `countedLoop`: `for (let i = ...; i < list.length; ...)`, its index and the list.
pub fn counted_loop(lp: Node) -> Option<(String, Node)> {
    let init = lp.node("init").filter(|init| init.is("VariableDeclaration"))?;
    let declarator = init.nodes("declarations").into_iter().next()?;
    let index = declarator
        .node("id")
        .filter(|id| id.is("Identifier"))?
        .name()?
        .into_owned();
    let test = lp
        .node("test")
        .filter(|test| test.is("BinaryExpression") && test.text("operator").as_deref() == Some("<"))?;
    test.node("left")
        .filter(|left| left.is("Identifier") && left.name().as_deref() == Some(index.as_str()))?;
    let bound = length_owner(test.node("right")?)?;
    Some((index, bound))
}
