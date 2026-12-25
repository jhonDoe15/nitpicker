//! The functions a field's change handler runs with the typed text.
use super::flow::{Run, Values, bindings_in, grown, mentions, mentions_outside_awaits};
use super::staleness::{is_pending, leaves, test_of};
use crate::typescript::rules::react::effects::{argument, callee_name};
use crate::typescript::rules::react::{const_function_of, defs_of, is_function, name_of, own_nodes};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const TEXT_EVENTS: [&str; 3] = ["onChange", "onInput", "onChangeText"];
const LOCKS: [&str; 5] = ["disabled", "readOnly", "editable", "isDisabled", "isReadOnly"];
const MAX_STEPS: usize = 2;
static PACED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)debounce|throttle").expect("pattern"));

/// `editable={true}`: an attribute that never changes locks nothing.
fn is_fixed(attribute: Node) -> bool {
    let value = attribute
        .node("value")
        .filter(|value| value.is("JSXExpressionContainer"));
    value
        .and_then(|value| value.node("expression"))
        .is_some_and(|expression| expression.is("Literal"))
}

/// The control waits between changes itself, or can be locked while a request runs.
fn is_paced(element: Node) -> bool {
    let names = element
        .nodes("attributes")
        .into_iter()
        .filter(|each| each.is("JSXAttribute"));
    let paced = names.into_iter().any(|each| {
        let name = name_of(each.node("name")).unwrap_or_default();
        (LOCKS.contains(&name.as_str()) && !is_fixed(each)) || PACED.is_match(&name)
    });
    paced || name_of(element.node("name")).is_some_and(|name| PACED.is_match(&name))
}

/// An element, a condition or a component around the control that takes it away while a request runs.
fn is_hidden(node: Node) -> bool {
    if node.is("JSXElement") {
        return node.node("openingElement").is_some_and(is_paced);
    }
    let asks_pending = |branch: Node| test_of(branch).is_some_and(is_pending);
    if is_function(node) {
        return own_nodes(node)
            .into_iter()
            .any(|each| leaves(each) && asks_pending(each));
    }
    asks_pending(node)
}

/// Whether anything around the attribute can keep a second change away while a request runs.
pub fn is_locked(attribute: Node) -> bool {
    attribute.ancestors().any(is_hidden)
}

pub fn text_handler(attribute: Node) -> Option<Node> {
    let name = name_of(attribute.node("name"))?;
    if !TEXT_EVENTS.contains(&name.as_str()) {
        return None;
    }
    attribute
        .node("value")
        .filter(|value| value.is("JSXExpressionContainer"))?
        .node("expression")
}

fn wrapped_function(declarator: Node) -> Option<Node> {
    let call = declarator.node("init").filter(|init| init.is("CallExpression"))?;
    let name = call.node("callee").and_then(callee_name)?;
    argument(call, 0).filter(|callback| name == "useCallback" && is_function(*callback))
}

/// The function an expression is, or the one a `const`, a declaration or `useCallback` names.
pub fn function_behind<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Node<'s>> {
    if is_function(node) {
        return Some(node);
    }
    let definitions = defs_of(scopes, node).filter(|_| node.is("Identifier"))?;
    let [definition] = definitions.as_slice() else {
        return None;
    };
    let wrapped = || wrapped_function(definition.node).filter(|_| definition.kind == DefKind::Variable);
    const_function_of(definition).or_else(wrapped)
}

pub fn function_name(function: Node) -> Option<String> {
    if function.is("FunctionDeclaration") {
        return name_of(function.node("id"));
    }
    let parent = function.parent()?;
    let holder = if parent.is("CallExpression") {
        parent.parent()?
    } else {
        parent
    };
    name_of(holder.node("id").filter(|_| holder.is("VariableDeclarator")))
}

fn parameters_of(scopes: &Scopes, function: Node, is_text: impl Fn(usize) -> bool) -> Values {
    let texts = function
        .nodes("params")
        .into_iter()
        .enumerate()
        .filter(|(index, _)| is_text(*index));
    let names = texts
        .flat_map(|(_, parameter)| parameter.descendants())
        .filter(|node| node.is("Identifier"));
    names
        .filter_map(|name| {
            let variable = variable_of(scopes, name)?;
            let declares = scopes
                .defs(variable)
                .iter()
                .any(|each| each.kind == DefKind::Parameter && each.name == name);
            declares.then_some(variable)
        })
        .collect()
}

fn text_in(scopes: &Scopes, function: Node, start: Values) -> Values {
    let carries = |value: Node, values: &Values| mentions_outside_awaits(scopes, value, values);
    grown(start, &bindings_in(scopes, function), carries)
}

fn runs_from<'s>(scopes: &Scopes<'_, 's>, run: &Run<'s>) -> Vec<Run<'s>> {
    let calls = own_nodes(run.function)
        .into_iter()
        .filter(|node| node.is("CallExpression"));
    calls
        .filter_map(|call| {
            let function =
                function_behind(scopes, call.node("callee")?).filter(|function| *function != run.function)?;
            let start = parameters_of(scopes, function, |index| {
                argument(call, index).is_some_and(|argument| mentions(scopes, argument, &run.text))
            });
            let text = (!start.is_empty()).then(|| text_in(scopes, function, start))?;
            Some(Run {
                function,
                text,
                call: Some(call),
            })
        })
        .collect()
}

/// Each way from the handler through at most two functions of the file, the handler first.
pub fn runs_of<'s>(scopes: &Scopes<'_, 's>, handler: Node<'s>) -> Vec<Vec<Run<'s>>> {
    let text = text_in(scopes, handler, parameters_of(scopes, handler, |index| index == 0));
    let mut paths = vec![vec![Run {
        function: handler,
        text,
        call: None,
    }]];
    let mut all = paths.clone();
    for _ in 0..MAX_STEPS {
        paths = paths
            .iter()
            .flat_map(|path| {
                let next = path.last().map(|last| runs_from(scopes, last)).unwrap_or_default();
                next.into_iter()
                    .map(|run| path.iter().cloned().chain([run]).collect::<Vec<_>>())
            })
            .collect();
        all.extend(paths.iter().cloned());
    }
    all
}
