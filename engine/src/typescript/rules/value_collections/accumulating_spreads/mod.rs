//! `no-accumulating-spread`: spreading a reduce accumulator or a loop accumulator into its own next value.
//! Ported from `no-accumulating-spread.mts`; the fixes and suggestions are not part of the report.
mod loops;
mod messages;
mod shapes;

use crate::typescript::rules::value_checks::bounds::guard::in_discriminant;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use loops::{inner, loop_sites, parenthesized};
use messages::{text_of, Kind};
use shapes::is_fixed_shape;

const RULE: &str = "no-accumulating-spread";
const FUNCTIONS: &[&str] = &["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];

fn property_name(member: Node) -> Option<String> {
    let property = member.node("property")?;
    if !member.flag("computed") {
        return property.is("Identifier").then(|| property.name().map(|name| name.into_owned())).flatten();
    }
    if property.is("Literal") {
        return property.text("value").map(|text| text.into_owned());
    }
    if property.is("TemplateLiteral") && property.nodes("expressions").is_empty() {
        let quasi = property.nodes("quasis").into_iter().next()?;
        return match quasi.get("value") {
            Value::Node(index) => quasi.view.at(index).text("cooked").map(|text| text.into_owned()),
            _ => None,
        };
    }
    None
}

fn is_reduce_call(node: Node) -> bool {
    if !node.is("CallExpression") || !(1..=2).contains(&node.nodes("arguments").len()) {
        return false;
    }
    let Some(callee) = node.node("callee") else { return false };
    let callee = if callee.is("ChainExpression") { callee.node("expression").unwrap_or(callee) } else { callee };
    callee.is("MemberExpression") && matches!(property_name(callee).as_deref(), Some("reduce" | "reduceRight"))
}

fn binding_identifier(parameter: Option<Node>) -> Option<Node> {
    let parameter = parameter?;
    if parameter.is("Identifier") {
        return Some(parameter);
    }
    parameter.node("left").filter(|left| parameter.is("AssignmentPattern") && left.is("Identifier"))
}

fn reduce_kind(call: Node) -> Kind {
    let initial = call.nodes("arguments").get(1).copied().filter(|initial| !initial.is("SpreadElement"));
    match initial.map(|initial| inner(initial).kind()) {
        Some("ArrayExpression") => Kind::ReduceArray,
        Some("ObjectExpression") => Kind::ReduceObject,
        _ => Kind::Reduce,
    }
}

fn reduce_report(function: Node, name: Node, spread: Node) -> Option<Kind> {
    let parameters: Vec<Node> = function
        .nodes("params")
        .into_iter()
        .filter(|parameter| !(parameter.is("Identifier") && parameter.name().as_deref() == Some("this")))
        .collect();
    if parameters.len() != 2 || binding_identifier(parameters.first().copied()) != Some(name) {
        return None;
    }
    let call = function.parent().filter(|call| is_reduce_call(*call))?;
    if call.nodes("arguments").first() != Some(&function) {
        return None;
    }
    let enclosing = spread.ancestors().find(|node| FUNCTIONS.contains(&node.kind()));
    (enclosing == Some(function)).then(|| reduce_kind(call))
}

fn spread_kind(context: &Context, scopes: &Scopes, spread: Node) -> Option<Kind> {
    let argument = spread.node("argument").filter(|argument| argument.is("Identifier"))?;
    if parenthesized(context, argument) || in_discriminant(argument) {
        return None;
    }
    let symbol = scopes.referenced(argument)?;
    let mut definitions = scopes.defs(symbol);
    definitions.sort_by_key(|definition| (definition.kind != DefKind::Parameter, definition.name.start()));
    let definition = definitions.first()?;
    match definition.kind {
        DefKind::Parameter => reduce_report(definition.node, definition.name, spread),
        DefKind::Variable => {
            let declaration = definition.node.parent().filter(|declaration| declaration.text("kind").as_deref() == Some("let"))?;
            let sites = loop_sites(context, scopes, symbol, declaration)?;
            sites.iter().find(|(candidate, _)| *candidate == spread).map(|(_, kind)| *kind)
        }
        _ => None,
    }
}

pub fn no_accumulating_spread(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let path = context.file.path.to_string();
    let mut found = Vec::new();
    for spread in view.nodes().filter(|node| node.is("SpreadElement")) {
        let Some(kind) = spread_kind(context, scopes, spread) else { continue };
        if !is_fixed_shape(spread) {
            found.push((spread.start(), spread.end(), text_of(kind, &path)));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
