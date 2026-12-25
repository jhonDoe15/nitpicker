//! `nested-lookup.mts`: a loop in a loop that only looks for the items that match.
use super::super::lookup::receivers::source_of;
use super::super::runs::number_value;
use super::super::scans::moving::{Search, moves_meanwhile};
use super::super::scans::repetition::is_repeated;
use super::comparison::{Comparison, Item, comparison_in, is_constant_value, item_of, sides_comparison};
use crate::typescript::rules::repeated_runs::{is_function, member_name, unwrapped};
use crate::typescript::rules::repeated_work::{first_def, text_of};
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

struct Inner<'v, 't> {
    list: Node<'v>,
    item: Item<'t>,
    body: Node<'v>,
    skip: &'static str,
}

fn for_of_inner<'t>(node: Node<'_>) -> Option<Inner<'_, 't>> {
    let left = node.node("left").filter(|left| left.is("VariableDeclaration"))?;
    let item = item_of(
        left.nodes("declarations")
            .first()
            .and_then(|declarator| declarator.node("id")),
    )?;
    Some(Inner {
        list: node.node("right")?,
        item,
        body: node.node("body")?,
        skip: "ContinueStatement",
    })
}

fn counter_of(node: Node) -> Option<String> {
    let init = node.node("init").filter(|init| init.is("VariableDeclaration"))?;
    let declared = *init.nodes("declarations").first()?;
    let id = declared.node("id").filter(|id| id.is("Identifier"))?;
    let start = declared.node("init").filter(|start| start.is("Literal"))?;
    if number_value(Some(start)) != Some(0.0) {
        return None;
    }
    id.name().map(Cow::into_owned)
}

fn bounded_list<'v>(test: Node<'v>, counter: &str) -> Option<Node<'v>> {
    if !test.is("BinaryExpression") || test.text("operator").as_deref() != Some("<") {
        return None;
    }
    let left = test.node("left")?;
    let right = test.node("right")?;
    let counted = left.is("Identifier") && left.name().as_deref() == Some(counter);
    if !counted || member_name(right).as_deref() != Some("length") {
        return None;
    }
    right.node("object")
}

fn counted_inner<'v, 't>(text: &'t str, node: Node<'v>) -> Option<Inner<'v, 't>> {
    let counter = counter_of(node)?;
    let list = bounded_list(node.node("test")?, &counter)?;
    let element = format!("{}[{counter}]", text_of(text, list));
    let item = Item::Element { text, element, counter };
    Some(Inner {
        list,
        item,
        body: node.node("body")?,
        skip: "ContinueStatement",
    })
}

fn each_inner<'t>(call: Node<'_>) -> Option<Inner<'_, 't>> {
    let callee = unwrapped(call.node("callee")?);
    if !callee.is("MemberExpression") || member_name(callee).as_deref() != Some("forEach") {
        return None;
    }
    let callback = call
        .list("arguments")
        .first()
        .copied()
        .flatten()
        .filter(|callback| is_function(*callback))?;
    let item = item_of(callback.list("params").first().copied().flatten())?;
    Some(Inner {
        list: callee.node("object")?,
        item,
        body: callback.node("body")?,
        skip: "ReturnStatement",
    })
}

fn statements_of(body: Node) -> Vec<Node> {
    if body.is("BlockStatement") {
        body.nodes("body")
    } else {
        vec![body]
    }
}

fn skips(node: Node, skip: &str) -> bool {
    matches!(statements_of(node).as_slice(), [only] if only.is(skip) && !(only.is("ReturnStatement") && only.node("argument").is_some()))
}

fn matched<'v>(inner: &Inner<'v, '_>) -> Option<Comparison<'v>> {
    let statements = statements_of(inner.body);
    let first = *statements.first().filter(|first| first.is("IfStatement"))?;
    if first.node("alternate").is_some() {
        return None;
    }
    let test = unwrapped(first.node("test")?);
    if test.is("BinaryExpression") && test.text("operator").as_deref() == Some("!==") {
        if !skips(first.node("consequent")?, inner.skip) {
            return None;
        }
        return sides_comparison(&inner.item, test.node("left")?, test.node("right")?);
    }
    if statements.len() != 1 {
        return None;
    }
    comparison_in(&inner.item, test)
}

fn is_file_constant<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let value = unwrapped(node);
    let definition = value.is("Identifier").then(|| first_def(scopes, value)).flatten();
    let Some(declarator) = definition
        .filter(|definition| definition.kind == DefKind::Variable)
        .map(|definition| definition.node)
    else {
        return false;
    };
    let Some(declaration) = declarator.parent() else {
        return false;
    };
    declaration.text("kind").as_deref() == Some("const")
        && declaration.parent().is_some_and(|program| program.is("Program"))
        && declarator.node("init").is_some_and(is_constant_value)
}

/// The inner list's name and the key, when an inner loop only looks for matching items.
pub fn nested_lookup<'v>(module: &Module<'_, '_, 'v>, text: &str, node: Node<'v>) -> Option<(String, String)> {
    let inner = match node.kind() {
        "ForOfStatement" => for_of_inner(node),
        "ForStatement" => counted_inner(text, node),
        "CallExpression" => each_inner(node),
        _ => None,
    }?;
    let comparison = matched(&inner)?;
    let list = unwrapped(inner.list);
    let source = source_of(module, text, list)?;
    let found = is_repeated(module, node, source.boundary)
        && !comparison.compared.iter().all(|value| is_file_constant(module, *value))
        && !moves_meanwhile(
            module,
            text,
            &Search {
                node,
                boundary: source.boundary,
                list,
                method: "for",
            },
            &comparison,
        );
    found.then(|| (source.name, comparison.keys.join(" and ")))
}
