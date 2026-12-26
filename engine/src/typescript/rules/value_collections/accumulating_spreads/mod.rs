//! `no-accumulating-spread`: spreading a reduce accumulator or a loop accumulator into its own next value.
//! Ported from `no-accumulating-spread.mts`.
mod fixes;
mod loops;
mod messages;
mod shapes;

use super::costly_forms::scans::fixed::{iterates_fixed_list, only_fixed_repeats};
use super::growing_copies::kept::{adds_entry, keeps_snapshots};
use super::growing_copies::repeated_region;
use super::growing_copies::spreads::{grown_property, helped_copy, named_reduce_call};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::fixes::Fixes;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::value_checks::bounds::guard::in_discriminant;
use fixes::fixes_of;
use loops::{inner, loop_sites, parenthesized};
use messages::{Kind, in_domain, property_text, text_of};
use oxc_semantic::SymbolId;
use shapes::is_fixed_shape;
use std::borrow::Cow;
use std::path::Path;

const RULE: &str = "no-accumulating-spread";
const FUNCTIONS: &[&str] = &["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];

fn property_name(member: Node) -> Option<String> {
    let property = member.node("property")?;
    if !member.flag("computed") {
        return property
            .is("Identifier")
            .then(|| property.name().map(Cow::into_owned))
            .flatten();
    }
    if property.is("Literal") {
        return property.text("value").map(Cow::into_owned);
    }
    if property.is("TemplateLiteral") && property.nodes("expressions").is_empty() {
        let quasi = property.nodes("quasis").into_iter().next()?;
        return match quasi.get("value") {
            Value::Node(index) => quasi.view.at(index).text("cooked").map(Cow::into_owned),
            _ => None,
        };
    }
    None
}

fn is_reduce_call(node: Node) -> bool {
    if !node.is("CallExpression") || !(1..=2).contains(&node.nodes("arguments").len()) {
        return false;
    }
    let Some(callee) = node.node("callee") else {
        return false;
    };
    let callee = if callee.is("ChainExpression") {
        callee.node("expression").unwrap_or(callee)
    } else {
        callee
    };
    callee.is("MemberExpression") && matches!(property_name(callee).as_deref(), Some("reduce" | "reduceRight"))
}

fn binding_identifier(parameter: Option<Node>) -> Option<Node> {
    let parameter = parameter?;
    if parameter.is("Identifier") {
        return Some(parameter);
    }
    parameter
        .node("left")
        .filter(|left| parameter.is("AssignmentPattern") && left.is("Identifier"))
}

fn reduce_kind(call: Node) -> Kind {
    let initial = call
        .nodes("arguments")
        .get(1)
        .copied()
        .filter(|initial| !initial.is("SpreadElement"));
    match initial.map(|initial| inner(initial).kind()) {
        Some("ArrayExpression") => Kind::ReduceArray,
        Some("ObjectExpression") => Kind::ReduceObject,
        _ => Kind::Reduce,
    }
}

fn reduce_report<'v>(
    module: &Module<'_, '_, 'v>,
    text: &str,
    function: Node<'v>,
    name: Node<'v>,
    spread: Node<'v>,
) -> Option<Site<'v>> {
    let parameters: Vec<Node> = function
        .nodes("params")
        .into_iter()
        .filter(|parameter| !(parameter.is("Identifier") && parameter.name().as_deref() == Some("this")))
        .collect();
    if parameters.len() != 2 || binding_identifier(parameters.first().copied()) != Some(name) {
        return None;
    }
    if spread.ancestors().find(|node| FUNCTIONS.contains(&node.kind())) != Some(function) {
        return None;
    }
    let inline = function
        .parent()
        .filter(|call| is_reduce_call(*call) && call.nodes("arguments").first() == Some(&function));
    let inline = inline.filter(|_| !function.is("FunctionDeclaration"));
    if inline.is_none()
        && !spread
            .parent()
            .is_some_and(|container| adds_entry(module, text, container))
    {
        return None;
    }
    let call = inline.or_else(|| named_reduce_call(module, function))?;
    (function.is("FunctionDeclaration") || !iterates_fixed_list(module, function)).then(|| Site {
        kind: reduce_kind(call),
        rewrite: inline.map(|_| Rewritten::Reduce(function)),
    })
}

fn parameter_report<'v>(
    context: &Context,
    module: &Module<'_, '_, 'v>,
    function: Node<'v>,
    name: Node<'v>,
    spread: Node<'v>,
) -> Option<Site<'v>> {
    reduce_report(module, context.file.text, function, name, spread).or_else(|| {
        let container = spread.parent()?;
        let kind = if container.is("ArrayExpression") {
            Kind::LoopArray
        } else {
            Kind::LoopObject
        };
        (FUNCTIONS.contains(&function.kind()) && helped_copy(module, context.file.text, spread, function, name))
            .then_some(Site { kind, rewrite: None })
    })
}

/// What a spread reports: its kind, and what its fix or suggestion rewrites.
struct Site<'v> {
    kind: Kind,
    rewrite: Option<Rewritten<'v>>,
}

/// The callback of a `reduce`, or the accumulator that a loop's first site rebuilds.
enum Rewritten<'v> {
    Reduce(Node<'v>),
    Loop(SymbolId),
}

fn spread_kind<'v>(context: &Context, module: &Module<'_, '_, 'v>, spread: Node<'v>) -> Option<Site<'v>> {
    let argument = spread.node("argument").filter(|argument| argument.is("Identifier"))?;
    if parenthesized(context, argument) || in_discriminant(argument) {
        return None;
    }
    let symbol = module.referenced(argument)?;
    let mut definitions = module.defs(symbol);
    definitions.sort_by_key(|definition| (definition.kind != DefKind::Parameter, definition.name.start()));
    let definition = definitions.first()?;
    match definition.kind {
        DefKind::Parameter => parameter_report(context, module, definition.node, definition.name, spread),
        DefKind::Variable => {
            let declaration = definition
                .node
                .parent()
                .filter(|declaration| declaration.text("kind").as_deref() == Some("let"))?;
            let sites = loop_sites(context, module, symbol, declaration)?;
            let target = definition.name.name().unwrap_or_default();
            let kept = repeated_region(spread, false)
                .is_some_and(|region| keeps_snapshots(context.file.text, region, &target));
            if kept || only_fixed_repeats(module, spread, definition.name) {
                return None;
            }
            let kind = sites
                .iter()
                .find(|(candidate, _)| *candidate == spread)
                .map(|(_, kind)| *kind)?;
            let primary = sites.first().is_some_and(|(first, _)| *first == spread);
            Some(Site {
                kind,
                rewrite: primary.then_some(Rewritten::Loop(symbol)),
            })
        }
        _ => None,
    }
}

pub fn no_accumulating_spread(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let path = context.file.path.to_string();
    let module = Module {
        scopes,
        path: Path::new(&path),
        imported: false,
    };
    let mut found = Vec::new();
    for spread in view.nodes().filter(|node| node.is("SpreadElement")) {
        if let Some(name) = grown_property(&module, context.file.text, spread).filter(|_| !is_fixed_shape(spread)) {
            found.push((spread.start(), spread.end(), property_text(&name), Fixes::default()));
            continue;
        }
        let Some(site) = spread_kind(context, &module, spread) else {
            continue;
        };
        if !is_fixed_shape(spread) {
            let fixes = fixes_of(context, scopes, &site, in_domain(&path));
            found.push((spread.start(), spread.end(), text_of(site.kind, &path), fixes));
        }
    }
    for (start, end, message, fixes) in found {
        context.report_fixing(RULE, (start, Some(end)), message, &fixes);
    }
}
