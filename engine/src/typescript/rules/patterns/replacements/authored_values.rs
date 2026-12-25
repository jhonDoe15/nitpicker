//! `authored-values.mts`: a replacement the author wrote, as a `String.raw` literal or an entry of a constant table.
use crate::typescript::rules::patterns::syntax::{resolve_constant, string_value, unwrapped};
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::changed_uses::is_changed;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

fn is_raw_literal(node: Node) -> bool {
    let tag = node
        .node("tag")
        .filter(|tag| node.is("TaggedTemplateExpression") && tag.is("MemberExpression"));
    let named = |part: Option<Node>, name: &str| part.is_some_and(|part| part.name().as_deref() == Some(name));
    tag.is_some_and(|tag| named(tag.node("object"), "String") && named(tag.node("property"), "raw"))
        && node
            .node("quasi")
            .is_some_and(|quasi| quasi.nodes("expressions").is_empty())
}

fn table_of<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Node<'v> {
    unwrapped(resolve_constant(scopes, unwrapped(node)))
}

fn is_written<'v>(scopes: &Scopes<'_, 'v>, node: Option<Node<'v>>) -> bool {
    node.map(|node| table_of(scopes, node))
        .is_some_and(|value| string_value(Some(value)).is_some() || is_raw_literal(value))
}

fn is_object_entry<'v>(scopes: &Scopes<'_, 'v>, member: Node<'v>) -> bool {
    let Some(table) = member.node("object").map(|object| table_of(scopes, object)) else {
        return false;
    };
    !member.node("object").is_some_and(|object| is_changed(scopes, object))
        && table.is("ObjectExpression")
        && !table.nodes("properties").is_empty()
        && table
            .nodes("properties")
            .into_iter()
            .all(|property| property.is("Property") && is_written(scopes, property.node("value")))
}

fn iterated_by(pattern: Node) -> Option<Node> {
    let holder = pattern.parent()?;
    if holder.is("VariableDeclarator") {
        let statement = holder.parent().and_then(|declaration| declaration.parent())?;
        return statement
            .is("ForOfStatement")
            .then(|| statement.node("right"))
            .flatten();
    }
    let call = holder
        .parent()
        .filter(|call| holder.is("ArrowFunctionExpression") && call.is("CallExpression"))?;
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let reducing = callee
        .node("property")
        .and_then(|property| property.name().map(|name| name.starts_with("reduce")))
        .unwrap_or(false);
    let row = holder.nodes("params").get(usize::from(reducing)).copied();
    (row == Some(pattern)).then(|| callee.node("object")).flatten()
}

fn is_row_value<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> bool {
    let Some(name) = defs(scopes, identifier)
        .into_iter()
        .next()
        .map(|definition| definition.name)
    else {
        return false;
    };
    let Some(pattern) = name.parent().filter(|pattern| pattern.is("ArrayPattern")) else {
        return false;
    };
    let Some(index) = pattern
        .list("elements")
        .iter()
        .position(|element| *element == Some(name))
    else {
        return false;
    };
    let Some(iterated) = iterated_by(pattern).filter(|iterated| !is_changed(scopes, *iterated)) else {
        return false;
    };
    let table = table_of(scopes, iterated);
    table.is("ArrayExpression")
        && !table.list("elements").is_empty()
        && table.list("elements").into_iter().all(|row| {
            row.is_some_and(|row| {
                row.is("ArrayExpression") && is_written(scopes, row.list("elements").get(index).copied().flatten())
            })
        })
}

pub fn is_authored_text<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let value = table_of(scopes, node);
    is_raw_literal(value)
        || (value.is("MemberExpression") && is_object_entry(scopes, value))
        || (value.is("Identifier") && is_row_value(scopes, value))
}
