//! `growing-copies/spread-sites.mts`: a property, a named reducer or a helper that copies on every pass.
use super::kept::adds_entry;
use super::{assigned_from, grows_every_pass};
use crate::typescript::rules::repeated_runs::{is_function, member_name, outer_of};
use crate::typescript::rules::repeated_work::{first_def, text_of};
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::costly_forms::lookup::written::is_short_list;

/// `grownProperty`: `target.name = [...target.name, more]` on every pass.
pub fn grown_property<'v>(module: &Module<'_, '_, 'v>, text: &str, spread: Node<'v>) -> Option<String> {
    let argument = spread
        .node("argument")
        .filter(|argument| argument.is("MemberExpression"))?;
    let site = assigned_from(spread.parent()?)?;
    let name = text_of(text, argument);
    let grows = site.node("left").is_some_and(|left| text_of(text, left) == name)
        && grows_every_pass(module, text, site, false);
    grows.then(|| name.to_string())
}

fn uses_of<'v>(scopes: &Scopes<'_, 'v>, function: Node<'v>) -> Vec<Node<'v>> {
    let declaration = if function.is("FunctionDeclaration") {
        Some(function)
    } else {
        function.parent()
    };
    let declaration = declaration.filter(|node| node.is("FunctionDeclaration") || node.is("VariableDeclarator"));
    let symbol = declaration
        .and_then(|node| node.node("id"))
        .and_then(|id| scopes.variable_named(id));
    symbol
        .map(|symbol| {
            scopes
                .references(symbol)
                .into_iter()
                .map(|reference| reference.identifier)
                .collect()
        })
        .unwrap_or_default()
}

fn reducing_call<'v>(module: &Module<'_, '_, 'v>, used: Node<'v>) -> Option<Node<'v>> {
    let call = used.parent().filter(|call| call.is("CallExpression"))?;
    if call.nodes("arguments").first() != Some(&used) {
        return None;
    }
    let callee = call
        .node("callee")
        .filter(|callee| matches!(member_name(*callee).as_deref(), Some("reduce" | "reduceRight")))?;
    let fixed = callee.node("object").is_some_and(|list| is_short_list(module, list));
    (!fixed).then_some(call)
}

/// `namedReduceCall`: the `reduce` that a function declared in this file is passed to.
pub fn named_reduce_call<'v>(module: &Module<'_, '_, 'v>, function: Node<'v>) -> Option<Node<'v>> {
    uses_of(module, function)
        .into_iter()
        .find_map(|used| reducing_call(module, used))
}

fn returned_from(function: Node, value: Node) -> bool {
    let outer = outer_of(value);
    let Some(parent) = outer.parent() else { return false };
    if parent == function {
        return function.node("body") == Some(outer);
    }
    parent.is("ReturnStatement") && outer.ancestors().find(|node| is_function(*node)) == Some(function)
}

fn feeds_back(text: &str, written: Node, uses: &[Node], at: usize) -> bool {
    let Some(assignment) = written.parent().filter(|parent| parent.is("AssignmentExpression")) else {
        return false;
    };
    let (Some(left), Some(call)) = (assignment.node("left"), assignment.node("right")) else {
        return false;
    };
    call.is("CallExpression")
        && call.node("callee").is_some_and(|callee| uses.contains(&callee))
        && call
            .nodes("arguments")
            .get(at)
            .is_some_and(|argument| text_of(text, *argument) == text_of(text, left))
}

fn grows_through_helper<'v>(
    module: &Module<'_, '_, 'v>,
    text: &str,
    used: Node<'v>,
    uses: &[Node<'v>],
    at: usize,
) -> bool {
    let call = used.parent().filter(|call| call.is("CallExpression"));
    let Some(site) = call.and_then(assigned_from) else {
        return false;
    };
    let Some(left) = site.node("left").filter(|left| left.is("Identifier")) else {
        return false;
    };
    let Some(declared) = first_def(module, left).map(|definition| definition.name) else {
        return false;
    };
    let Some(symbol) = module.variable_named(left) else {
        return false;
    };
    let mut writes = module
        .references(symbol)
        .into_iter()
        .filter(|reference| reference.write && reference.identifier != declared);
    writes.all(|reference| feeds_back(text, reference.identifier, uses, at))
        && grows_every_pass(module, text, site, false)
}

/// `helpedCopy`: whether a function of this file returns the copy that a loop keeps feeding back to it.
pub fn helped_copy<'v>(
    module: &Module<'_, '_, 'v>,
    text: &str,
    spread: Node<'v>,
    function: Node<'v>,
    name: Node<'v>,
) -> bool {
    let Some(container) = spread.parent() else { return false };
    let Some(at) = function
        .list("params")
        .iter()
        .position(|parameter| *parameter == Some(name))
    else {
        return false;
    };
    if !returned_from(function, container) || !adds_entry(module, text, container) {
        return false;
    }
    let uses = uses_of(module, function);
    uses.iter()
        .any(|used| grows_through_helper(module, text, *used, &uses, at))
}
