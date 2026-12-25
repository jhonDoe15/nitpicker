//! `tables/callers.mts`: whether the code that builds a table runs once per item with the same list.
use super::super::runs::eslint_references;
use super::super::scans::fixed::iterates_fixed_list;
use super::super::scans::repetition::runs_once;
use super::changes::changes_within;
use super::inputs::{Inputs, inputs_of};
use super::reads::{is_member_read, is_polling};
use crate::typescript::rules::repeated_runs::invariance::{Repeat, innermost_repeat, invariant_in, is_plain_path};
use crate::typescript::rules::repeated_runs::{
    Role, callback_role, called_member, is_function, member_chain, outer_of, runs_on_one_value,
};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::nodes::function_binding;
use crate::typescript::rules::support::view::Node;

const MAX_CALLERS: usize = 20;

/// The code around a node, up to the function that holds it or the whole file.
fn holder_of(node: Node) -> Node {
    let mut holder = node;
    for ancestor in node.ancestors() {
        holder = ancestor;
        if is_function(ancestor) && callback_role(ancestor) != Some(Role::Callback) && !runs_on_one_value(ancestor) {
            break;
        }
    }
    holder
}

/// The loops and iterating callbacks around a node that go over more than a few items, the closest first.
fn open_repeats<'v>(module: &Module<'_, '_, 'v>, node: Node<'v>) -> Vec<Repeat<'v>> {
    let around = std::iter::successors(innermost_repeat(node), |repeat| innermost_repeat(repeat.node));
    around
        .filter(|repeat| !iterates_fixed_list(module, repeat.node))
        .collect()
}

fn stays_in<'v>(module: &Module<'_, '_, 'v>, value: Node<'v>, repeat: Node<'v>) -> bool {
    let root = *member_chain(value).last().expect("chain");
    is_plain_path(value)
        && root.is("Identifier")
        && !(is_polling(repeat) && is_member_read(root))
        && invariant_in(module, value, repeat)
        && !changes_within(module, root, Some(repeat))
}

/// `repeatsInPlace`: the table is built in the loop itself.
pub fn repeats_in_place<'v>(module: &Module<'_, '_, 'v>, node: Node<'v>, given: Node<'v>) -> bool {
    open_repeats(module, node).into_iter().any(|repeat| {
        let inputs = inputs_of(module, repeat.node, &[given]).filter(|inputs| inputs.parameters.is_empty());
        inputs.is_some() && !runs_once(node, holder_of(repeat.node))
    })
}

fn is_same_per_item<'v>(
    module: &Module<'_, '_, 'v>,
    call: Node<'v>,
    (given, inputs): (&[Node<'v>], &Inputs<'v>),
) -> bool {
    open_repeats(module, call).into_iter().any(|repeat| {
        given.iter().all(|value| stays_in(module, *value, repeat.node))
            && !inputs.around.iter().any(|name| repeat.node.contains(*name))
            && !runs_once(call, holder_of(repeat.node))
    })
}

fn uses_of<'v>(module: &Module<'_, '_, 'v>, function: Node<'v>) -> Vec<Node<'v>> {
    let Some((name, symbol)) =
        function_binding(outer_of(function)).and_then(|name| Some((name, variable_of(module, name)?)))
    else {
        return Vec::new();
    };
    let references = eslint_references(module, symbol)
        .into_iter()
        .map(|reference| reference.identifier);
    references
        .filter(|used| *used != name && !function.contains(*used))
        .collect()
}

fn iterates_with<'v>(module: &Module<'_, '_, 'v>, used: Node<'v>) -> bool {
    let list = used
        .parent()
        .and_then(called_member)
        .and_then(|callee| callee.node("object"));
    callback_role(used) == Some(Role::Callback) && list.is_some_and(|list| !super::is_short_list(module, list))
}

/// The arguments a call gives for the parameters, unless one is missing or spread.
fn given_to<'v>(call: Node<'v>, inputs: &Inputs<'v>) -> Option<Vec<Node<'v>>> {
    let arguments = call.nodes("arguments");
    if arguments.iter().any(|argument| argument.is("SpreadElement")) {
        return None;
    }
    inputs
        .parameters
        .iter()
        .map(|index| arguments.get(*index).copied())
        .collect()
}

/// `isCalledPerItem`: a loop calls the function with the same list for every item, itself or through other functions.
pub fn is_called_per_item<'v>(module: &Module<'_, '_, 'v>, function: Node<'v>, given: Node<'v>) -> bool {
    let Some(inputs) = inputs_of(module, function, &[given]) else {
        return false;
    };
    let mut callers = vec![(function, inputs)];
    let mut next = 0;
    while let Some((function, inputs)) = callers.get(next).cloned() {
        next += 1;
        for used in uses_of(module, function) {
            if inputs.parameters.is_empty() && iterates_with(module, used) {
                return true;
            }
            let call = used
                .parent()
                .filter(|call| call.is("CallExpression") && call.node("callee") == Some(used));
            let Some((call, given)) = call.and_then(|call| Some((call, given_to(call, &inputs)?))) else {
                continue;
            };
            if is_same_per_item(module, call, (&given, &inputs)) {
                return true;
            }
            let Some(caller) = call.ancestors().find(|ancestor| is_function(*ancestor)) else {
                continue;
            };
            let known = callers.len() >= MAX_CALLERS
                || callers.iter().any(|(known, _)| *known == caller)
                || inputs.around.iter().any(|name| caller.contains(*name));
            if let Some(mut outer) = inputs_of(module, caller, &given).filter(|_| !known) {
                outer.around.extend(&inputs.around);
                callers.push((caller, outer));
            }
        }
    }
    false
}
