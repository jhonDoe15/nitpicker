//! `comparators.mts`: comparators that order two items by the same path read on each, so one pass gives the item the
//! sort would.
use crate::typescript::rules::Context;
use crate::typescript::rules::collections::fixes::reduce::sole_returned_value;
use crate::typescript::rules::patterns::syntax::operands_of;
use crate::typescript::rules::repeated_runs::{member_name, some_node, unwrapped};
use crate::typescript::rules::repeated_work::{first_def, is_const_declarator};
use crate::typescript::rules::support::fixes::edits::text_of;
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;

const NUMERIC_READS: &[&str] = &["getTime", "valueOf"];

/// The names of the two items, and the test that the candidate comes first.
pub struct Comparator {
    pub candidate: String,
    pub best: String,
    pub less: String,
}

type Parameters = (String, String);

fn plain_method_call(node: Node) -> Option<Node> {
    let call = Some(node).filter(|node| node.is("CallExpression") && !node.flag("optional"))?;
    let callee = unwrapped(call.node("callee")?);
    (callee.is("MemberExpression") && !callee.flag("optional")).then_some(callee)
}

fn step_of(current: Node, outermost: bool) -> Option<(String, Node)> {
    if current.is("MemberExpression") {
        if current.flag("optional") || current.flag("computed") {
            return None;
        }
        return Some((
            format!(".{}", member_name(current)?),
            unwrapped(current.node("object")?),
        ));
    }
    let callee = plain_method_call(current).filter(|_| outermost && current.list("arguments").is_empty())?;
    let name = member_name(callee).filter(|name| NUMERIC_READS.contains(&name.as_str()))?;
    Some((format!(".{name}()"), unwrapped(callee.node("object")?)))
}

/// `pathKey`: the plain members read on the parameter.
fn path_key(node: Node, parameter: &str) -> Option<String> {
    let mut current = unwrapped(node);
    let mut steps = Vec::new();
    while !current.is("Identifier") {
        let (text, next) = step_of(current, steps.is_empty())?;
        steps.push(text);
        current = next;
    }
    steps.reverse();
    (current.name().as_deref() == Some(parameter)).then(|| steps.concat())
}

fn mirrored(left: Node, right: Node, (first, second): &Parameters) -> bool {
    [(first, second), (second, first)].into_iter().any(|(one, other)| {
        let key = path_key(left, one);
        key.is_some() && key == path_key(right, other)
    })
}

fn is_locale_order(node: Node, parameters: &Parameters) -> bool {
    let Some(callee) =
        plain_method_call(node).filter(|callee| member_name(*callee).as_deref() == Some("localeCompare"))
    else {
        return false;
    };
    match (callee.node("object"), node.list("arguments").as_slice()) {
        (Some(object), [Some(argument)]) => !argument.is("SpreadElement") && mirrored(object, *argument, parameters),
        _ => false,
    }
}

fn is_order_term(term: Node, parameters: &Parameters) -> bool {
    let current = unwrapped(term);
    if !current.is("BinaryExpression") || current.text("operator").as_deref() != Some("-") {
        return is_locale_order(current, parameters);
    }
    matches!((current.node("left"), current.node("right")), (Some(left), Some(right)) if mirrored(left, right, parameters))
}

fn parameters_of(function: Node) -> Option<Parameters> {
    let params = function.list("params");
    let [Some(first), Some(second)] = params.as_slice() else {
        return None;
    };
    if function.flag("async") || !first.is("Identifier") || !second.is("Identifier") {
        return None;
    }
    let names = (name_of(Some(*first))?, name_of(Some(*second))?);
    (names.0 != names.1).then_some(names)
}

fn order_of(context: &Context, function: Node) -> Option<Comparator> {
    let parameters = parameters_of(function)?;
    let body = sole_returned_value(function)?;
    if some_node(function, &mut |node| node.is("ThisExpression")) {
        return None;
    }
    let terms = operands_of(unwrapped(body), "||");
    if !terms.iter().all(|term| is_order_term(*term, &parameters)) {
        return None;
    }
    let text = text_of(context, body);
    let less = if terms.len() > 1 {
        format!("({text}) < 0")
    } else {
        format!("{text} < 0")
    };
    let (candidate, best) = parameters;
    Some(Comparator { candidate, best, less })
}

fn declared_function<'v>(context: &Context<'_, 'v>, identifier: Node<'v>) -> Option<Node<'v>> {
    let (_, scopes) = context.estree?;
    let definition = first_def(scopes, identifier)?;
    match definition.kind {
        DefKind::FunctionName => {
            Some(definition.node).filter(|node| node.is("FunctionDeclaration") && !node.flag("generator"))
        }
        DefKind::Variable if is_const_declarator(definition.node) => definition
            .node
            .node("init")
            .filter(|init| init.is("ArrowFunctionExpression")),
        _ => None,
    }
}

fn referenced_comparator<'v>(context: &Context<'_, 'v>, identifier: Node<'v>) -> Option<Comparator> {
    order_of(context, declared_function(context, identifier)?)?;
    let name = identifier.name()?;
    let candidate = if name == "candidate" { "next" } else { "candidate" };
    let best = if name == "best" { "top" } else { "best" };
    Some(Comparator {
        candidate: candidate.to_string(),
        best: best.to_string(),
        less: format!("{name}({candidate}, {best}) < 0"),
    })
}

/// `comparatorOf`: the order the sort uses, where a sort without one orders strings only.
pub fn comparator_of<'v>(context: &Context<'_, 'v>, argument: Option<Node<'v>>, is_text: bool) -> Option<Comparator> {
    let Some(argument) = argument else {
        return is_text.then(|| Comparator {
            candidate: "candidate".to_string(),
            best: "best".to_string(),
            less: "candidate < best".to_string(),
        });
    };
    if argument.is("Identifier") {
        return referenced_comparator(context, argument);
    }
    argument
        .is("ArrowFunctionExpression")
        .then(|| order_of(context, argument))
        .flatten()
}
