//! `react-pure-state-updater`: a state updater or reducer that calls a setter or a prop callback, or changes its
//! state parameter in place.
use super::collections::{Mutators, parameter_mutators, state_mutators};
use super::{is_write, setter_pair};
use crate::typescript::rules::Context;
use crate::typescript::rules::react::effects::argument;
use crate::typescript::rules::react::names::{function_label, is_component_name, unwrapped};
use crate::typescript::rules::react::{hook_name, is_function, name_of, own_nodes, references_of};
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const RULE: &str = "react-pure-state-updater";
const NESTED_UPDATE: &str = "`{name}` is called inside {where}, which React may run more than once (twice under StrictMode), so the inner update repeats. Compute the next value first, then call each setter in the handler, one after the other.";
const PROP_CALLBACK: &str = "`{name}` is a prop callback called inside {where}, which React may run more than once (twice under StrictMode) and while it renders. Compute the next value first, then call the setter and `{name}` in the handler.";
const MUTATION: &str = "This changes `{name}`, the previous state, in place inside {where}, so React sees the same reference or applies the change twice. Return a new value: `[...{name}, item]`, `{ ...{name}, key: value }`, `new Set({name}).add(item)`.";

struct Pure<'s> {
    function: Node<'s>,
    place: &'static str,
    mutators: Mutators,
}

struct Report<'s> {
    node: Node<'s>,
    template: &'static str,
    name: String,
}

fn component_parameter<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<(Node<'s>, Option<Node<'s>>)> {
    let definition = defs(scopes, node.is("Identifier").then_some(node)?)
        .into_iter()
        .next()?;
    let component = function_label(definition.node).is_some_and(|label| is_component_name(Some(&label)));
    let props = definition.node.list("params").first().copied().flatten();
    (definition.kind == DefKind::Parameter && component).then_some((definition.name, props))
}

fn is_prop_callback(scopes: &Scopes, callee: Node) -> bool {
    let target = unwrapped(callee);
    if target.is("MemberExpression") {
        let owner = target
            .node("object")
            .and_then(|object| component_parameter(scopes, object));
        return !target.flag("computed") && owner.is_some_and(|(name, props)| props == Some(name));
    }
    let owner = component_parameter(scopes, target);
    owner.is_some_and(|(name, props)| props.is_some_and(|props| props.is("ObjectPattern") && props.contains(name)))
}

fn effect_of<'s>(context: &Context, scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Report<'s>> {
    if !node.is("CallExpression") {
        return None;
    }
    let callee = node.node("callee")?;
    let name = context.file.text[callee.start() as usize..callee.end() as usize].to_string();
    if setter_pair(scopes, callee).is_some() {
        return Some(Report {
            node,
            template: NESTED_UPDATE,
            name,
        });
    }
    let parent = node.parent()?;
    let holder = if parent.is("ChainExpression") {
        parent.parent()?
    } else {
        parent
    };
    (holder.is("ExpressionStatement") && is_prop_callback(scopes, callee)).then_some(Report {
        node,
        template: PROP_CALLBACK,
        name,
    })
}

fn member_root(identifier: Node) -> Node {
    let mut top = identifier;
    while let Some(parent) = top
        .parent()
        .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(top))
    {
        top = parent;
    }
    top
}

fn changes_in_place<'s>(identifier: Node<'s>, mutators: Mutators) -> Option<Node<'s>> {
    let direct = identifier.parent()?;
    let top = member_root(identifier);
    let holder = top.parent().filter(|_| top != identifier)?;
    let assigned = (holder.is("AssignmentExpression") && holder.node("left") == Some(top))
        || holder.is("UpdateExpression")
        || (holder.is("UnaryExpression") && holder.text("operator").as_deref() == Some("delete"));
    let called = holder.is("CallExpression")
        && holder.node("callee") == Some(top)
        && top == direct
        && !direct.flag("computed")
        && name_of(direct.node("property")).is_some_and(|name| mutators.contains(&name.as_str()));
    (assigned || called).then_some(holder)
}

fn mutations_of<'s>(scopes: &Scopes<'_, 's>, pure: &Pure<'s>) -> Vec<Report<'s>> {
    let Some(parameter) = pure
        .function
        .list("params")
        .first()
        .copied()
        .flatten()
        .filter(|parameter| parameter.is("Identifier"))
    else {
        return Vec::new();
    };
    let name = name_of(Some(parameter)).unwrap_or_default();
    let own_name = pure
        .function
        .node("id")
        .filter(|id| name_of(Some(*id)).as_deref() == Some(name.as_str()));
    let symbol = match own_name {
        Some(_) if pure.function.is("FunctionExpression") => None,
        Some(id) => scopes.variable_named(id),
        None => scopes.variable_named(parameter),
    };
    let references = symbol.map(|symbol| references_of(scopes, symbol)).unwrap_or_default();
    if references.iter().any(is_write) {
        return Vec::new();
    }
    let changes = references
        .iter()
        .filter_map(|reference| changes_in_place(reference.identifier, pure.mutators));
    changes
        .map(|node| Report {
            node,
            template: MUTATION,
            name: name.clone(),
        })
        .collect()
}

fn declared_function<'s>(scopes: &Scopes<'_, 's>, argument: Node<'s>) -> Option<Node<'s>> {
    if !argument.is("Identifier") {
        return Some(argument);
    }
    let definition = defs(scopes, argument).into_iter().next()?;
    if definition.kind == DefKind::Variable {
        definition.node.node("init")
    } else {
        Some(definition.node)
    }
}

fn reducer_of<'s>(scopes: &Scopes<'_, 's>, argument: Option<Node<'s>>) -> Option<Pure<'s>> {
    let function = declared_function(scopes, argument?).filter(|function| is_function(*function))?;
    let state = function
        .list("params")
        .first()
        .copied()
        .flatten()
        .filter(|state| state.is("Identifier"));
    let mutators = state.map_or(&[][..], |state| parameter_mutators(scopes, state));
    Some(Pure {
        function,
        place: "a reducer",
        mutators,
    })
}

fn pure_function_of<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Pure<'s>> {
    let callee = node.node("callee")?;
    let first = argument(node, 0);
    if hook_name(scopes, callee).as_deref() == Some("useReducer") {
        return reducer_of(scopes, first);
    }
    let pair = setter_pair(scopes, callee).filter(|pair| pair.hook == "useState")?;
    let function = first.filter(|first| is_function(*first))?;
    Some(Pure {
        function,
        place: "a state updater",
        mutators: state_mutators(scopes, pair.call),
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut reported: Vec<Node> = Vec::new();
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(pure) = pure_function_of(scopes, node) else {
            continue;
        };
        let Some(body) = pure.function.node("body") else {
            continue;
        };
        let effects = own_nodes(body)
            .into_iter()
            .filter_map(|inner| effect_of(context, scopes, inner));
        for report in effects.chain(mutations_of(scopes, &pure)) {
            if !reported.contains(&report.node) {
                reported.push(report.node);
                found.push((
                    report.node,
                    report
                        .template
                        .replace("{where}", pure.place)
                        .replace("{name}", &report.name),
                ));
            }
        }
    }
    for (node, text) in found {
        context.report_range(RULE, node.start(), Some(node.end()), text);
    }
}
