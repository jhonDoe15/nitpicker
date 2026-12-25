//! `made-parts.mts`: the list an inner loop fills from a part, and the rows a query of a part returned.
use crate::typescript::rules::collections::loops::Site;
use crate::typescript::rules::io_loops::parts::queries_part;
use crate::typescript::rules::io_loops::parts::values::Values;
use crate::typescript::rules::loop_repeats::bounded::pass_changes::pass_nodes;
use crate::typescript::rules::loop_repeats::names::{callee_name, descendants, is_function, pattern_names};
use crate::typescript::rules::loop_repeats::paging::names_in;
use crate::typescript::rules::support::nodes::{TYPE_WRAPPERS, unwrap};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

struct Walk<'v> {
    list: Node<'v>,
    item: Node<'v>,
    body: Node<'v>,
}

fn walk_of(node: Node) -> Option<Walk> {
    if node.is("ForOfStatement") {
        let left = node.node("left")?;
        let item = if left.is("VariableDeclaration") {
            left.nodes("declarations").first()?.node("id")?
        } else {
            left
        };
        return Some(Walk {
            list: node.node("right")?,
            item,
            body: node.node("body")?,
        });
    }
    let callee = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))?;
    if callee_name(Some(callee)) != "forEach" {
        return None;
    }
    let callback = node
        .nodes("arguments")
        .first()
        .copied()
        .filter(|callback| is_function(*callback))?;
    let item = callback.list("params").first().copied().flatten()?;
    Some(Walk {
        list: callee.node("object")?,
        item,
        body: callback.node("body")?,
    })
}

fn starts_empty(values: Values, variable: SymbolId, nodes: &[Node]) -> bool {
    let definitions = values.scopes.defs(variable);
    nodes.iter().any(|node| {
        let empty = node.is("VariableDeclarator")
            && node
                .node("init")
                .is_some_and(|init| init.is("ArrayExpression") && init.list("elements").is_empty());
        empty && definitions.iter().any(|definition| definition.node == *node)
    })
}

fn filled_by(values: Values, walk: &Walk, nodes: &[Node]) -> Vec<SymbolId> {
    let items = pattern_names(Some(walk.item));
    let pushes = descendants(walk.body, is_function).into_iter().filter(|call| {
        call.is("CallExpression")
            && callee_name(call.node("callee")) == "push"
            && call.nodes("arguments").into_iter().any(|argument| {
                let read = names_in(argument);
                items.iter().any(|item| read.contains(item))
            })
    });
    let lists = pushes.filter_map(|call| {
        let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
        let object = callee.node("object").filter(|object| object.is("Identifier"))?;
        values.scopes.variable_by_name(&object.name()?, object.start())
    });
    lists
        .filter(|variable| starts_empty(values, *variable, nodes))
        .collect()
}

fn filled_lists(values: Values, parts: &[SymbolId], found: &Site) -> Vec<SymbolId> {
    let nodes = pass_nodes(found.node());
    let walks = nodes.iter().filter_map(|node| walk_of(*node)).filter(|walk| {
        let lists = |part: &SymbolId| values.scopes.references(*part);
        parts
            .iter()
            .any(|part| lists(part).iter().any(|reference| reference.identifier == walk.list))
    });
    walks.flat_map(|walk| filled_by(values, &walk, &nodes)).collect()
}

fn queried_rows<'v>(values: Values<'_, '_, 'v>, parts: &[SymbolId], found: &Site<'v>) -> Option<Vec<SymbolId>> {
    let mut rows = Vec::new();
    for declarator in pass_nodes(found.node())
        .into_iter()
        .filter(|node| node.is("VariableDeclarator"))
    {
        let Some(id) = declarator.node("id").filter(|id| id.is("Identifier")) else {
            continue;
        };
        let Some(init) = declarator.node("init") else { continue };
        let value = unwrap(init, TYPE_WRAPPERS);
        let call = value.node("argument").filter(|_| value.is("AwaitExpression"));
        let Some(call) = call.filter(|call| call.is("CallExpression")) else {
            continue;
        };
        if queries_part(values, call, parts, found)? {
            rows.extend(values.scopes.variable_named(id));
        }
    }
    Some(rows)
}

/// `withMadeParts`; `None` when the compiler refused.
pub fn with_made_parts<'v>(
    values: Values<'_, '_, 'v>,
    parts: Vec<SymbolId>,
    found: &Site<'v>,
) -> Option<Vec<SymbolId>> {
    let mut known = values.with_made(parts, found)?;
    loop {
        let mut added = filled_lists(values, &known, found);
        added.extend(queried_rows(values, &known, found)?);
        added.retain(|variable| !known.contains(variable));
        if added.is_empty() {
            return Some(known);
        }
        known.extend(added);
        known = values.with_made(known, found)?;
    }
}
