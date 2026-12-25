//! `no-scan-per-call-over-fixed-collection`: a function that scans an unchanging collection for its parameter and runs
//! from a loop or many call sites.
use super::call_sites::called_repeatedly;
use super::fixed_sources::fixed_source;
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::invariance::innermost_repeat;
use crate::typescript::rules::repeated_runs::is_function;
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

const RULE: &str = "no-scan-per-call-over-fixed-collection";
const SCANS: &[&str] = &["find", "findIndex", "findLast", "findLastIndex", "some", "filter"];
const MESSAGE: &str = "This function scans every element of a collection that does not change after it is set up, looking for one that matches its parameter, and it runs from a loop or from many call sites, so each call repeats the whole scan. Build an index once (a Map from the compared value to the element, filled where the collection is filled) and look the parameter up in it.";

type Names = HashSet<String>;

fn is_property_name(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    (parent.is("MemberExpression") && parent.node("property") == Some(node) && !parent.flag("computed"))
        || (parent.is("Property")
            && parent.node("key") == Some(node)
            && !parent.flag("computed")
            && !parent.flag("shorthand"))
}

fn names_in(node: Node) -> Names {
    std::iter::once(node)
        .chain(node.subtree())
        .filter(|inner| inner.is("Identifier") && !is_property_name(*inner))
        .filter_map(|inner| inner.name().map(|name| name.into_owned()))
        .collect()
}

fn reads(node: Node, names: &Names) -> bool {
    names_in(node).iter().any(|name| names.contains(name))
}

fn compares_parameter(test: Option<Node>, element: &Names, parameters: &Names) -> bool {
    let Some(test) = test.filter(|test| test.is("BinaryExpression")) else {
        return false;
    };
    if !matches!(test.text("operator").as_deref(), Some("===" | "==")) {
        return false;
    }
    let sides = [test.node("left"), test.node("right")];
    (0..2).any(|index| {
        sides[index].is_some_and(|side| reads(side, element))
            && sides[1 - index].is_some_and(|other| !reads(other, element) && reads(other, parameters))
    })
}

fn callback_test(callback: Option<Node>) -> Option<Node> {
    let callback = callback.filter(|callback| {
        (callback.is("ArrowFunctionExpression") || callback.is("FunctionExpression"))
            && callback.nodes("params").len() == 1
    })?;
    let body = callback.node("body")?;
    if !body.is("BlockStatement") {
        return Some(body);
    }
    let statements = body.list("body");
    match statements.as_slice() {
        [Some(only)] if only.is("ReturnStatement") => only.node("argument"),
        _ => None,
    }
}

fn parameter_names(function: Node) -> Names {
    function.nodes("params").into_iter().flat_map(names_in).collect()
}

fn scanned_by_call<'v>(call: Node<'v>, parameters: &Names) -> Option<Node<'v>> {
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    if !SCANS.contains(&name_of(callee.node("property")).unwrap_or_default().as_str()) {
        return None;
    }
    let callback = call.list("arguments").first().copied().flatten();
    let element = callback
        .filter(|callback| is_function(*callback))
        .map(parameter_names)
        .unwrap_or_default();
    compares_parameter(callback_test(callback), &element, parameters)
        .then(|| callee.node("object"))
        .flatten()
}

fn scanned_by_loop<'v>(node: Node<'v>, parameters: &Names) -> Option<Node<'v>> {
    let element = node.node("left").map(names_in).unwrap_or_default();
    let body = node.node("body")?;
    let returns = std::iter::once(body).chain(body.subtree()).any(|inner| {
        inner.is("IfStatement")
            && compares_parameter(inner.node("test"), &element, parameters)
            && inner.node("consequent").is_some_and(|consequent| {
                std::iter::once(consequent)
                    .chain(consequent.subtree())
                    .any(|exit| exit.is("ReturnStatement"))
            })
    });
    if returns { node.node("right") } else { None }
}

fn check_node(scopes: &Scopes, node: Node) -> bool {
    let Some(function) = node.ancestors().find(|ancestor| is_function(*ancestor)) else {
        return false;
    };
    if innermost_repeat(node).is_some() {
        return false;
    }
    let parameters = parameter_names(function);
    let scanned = if node.is("CallExpression") {
        scanned_by_call(node, &parameters)
    } else {
        scanned_by_loop(node, &parameters)
    };
    scanned.is_some_and(|scanned| {
        !reads(scanned, &parameters) && fixed_source(scopes, scanned) && called_repeatedly(scopes, function)
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let found: Vec<Node> = view
        .nodes()
        .filter(|node| (node.is("CallExpression") || node.is("ForOfStatement")) && check_node(scopes, *node))
        .collect();
    for node in found {
        context.report_range(RULE, node.start(), Some(node.end()), MESSAGE.to_string());
    }
}
