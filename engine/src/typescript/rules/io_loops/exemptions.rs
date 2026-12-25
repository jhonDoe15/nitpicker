//! `concurrent-batches.mts` and `unexecuted-calls.mts`: a callback or a pushed promise that runs concurrently under
//! `Promise.all`, and a query builder that is only built, not run, in the loop.
use crate::typescript::rules::held_scopes::estree_calls::call_view;
use crate::typescript::rules::loop_repeats::chains::{
    Execution, execution_of, inner_calls, is_combinator_call, outer_calls,
};
use crate::typescript::rules::loop_repeats::names::{name_of, never};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const FRAGMENT_BUILDERS: [&str; 3] = ["raw", "createQueryBuilder", "createQueryRunner"];

fn is_combinator_argument(node: Node) -> bool {
    let parent = node.parent();
    is_combinator_call(parent) && parent.is_some_and(|parent| parent.nodes("arguments").contains(&node))
}

fn is_method_call(node: Option<Node>, name: &str) -> bool {
    let callee = node
        .filter(|node| node.is("CallExpression"))
        .and_then(|call| call.node("callee"));
    callee.is_some_and(|callee| {
        callee.is("MemberExpression") && name_of(callee.node("property")).as_deref() == Some(name)
    })
}

fn is_push_target(identifier: Node) -> bool {
    let member = identifier
        .parent()
        .filter(|member| member.is("MemberExpression") && member.node("object") == Some(identifier));
    member.is_some_and(|member| is_method_call(member.parent(), "push"))
}

fn only_combined(scopes: &Scopes, variable: Option<SymbolId>, allowed: fn(Node) -> bool) -> bool {
    let Some(variable) = variable else { return false };
    let declared: Vec<Node> = scopes
        .defs(variable)
        .into_iter()
        .map(|definition| definition.name)
        .collect();
    let uses: Vec<Node> = scopes
        .references(variable)
        .into_iter()
        .map(|reference| reference.identifier)
        .filter(|identifier| !declared.contains(identifier))
        .collect();
    uses.iter().any(|identifier| is_combinator_argument(*identifier))
        && uses
            .iter()
            .all(|identifier| is_combinator_argument(*identifier) || allowed(*identifier))
}

fn mapped_constant(scopes: &Scopes, call: Node) -> bool {
    let Some(declarator) = call
        .parent()
        .filter(|declarator| declarator.is("VariableDeclarator") && declarator.node("init") == Some(call))
    else {
        return false;
    };
    let constant = declarator
        .parent()
        .is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"));
    let id = declarator.node("id").filter(|id| id.is("Identifier") && constant);
    only_combined(scopes, id.and_then(|id| scopes.variable_named(id)), never)
}

/// `isConcurrentBatch`: the iteration call of a callback feeds `Promise.all`, or is a `map` into a constant
/// only `Promise.all` reads.
pub fn is_concurrent_batch(scopes: &Scopes, callback: Node) -> bool {
    let Some(call) = callback.parent() else { return false };
    is_combinator_call(call.parent()) || (is_method_call(Some(call), "map") && mapped_constant(scopes, call))
}

/// `isPushedForConcurrency`: the call is pushed onto an array that only `Promise.all` reads.
pub fn is_pushed_for_concurrency(scopes: &Scopes, call: Node) -> bool {
    let Some(push) = call
        .parent()
        .filter(|push| is_method_call(Some(*push), "push") && push.nodes("arguments").contains(&call))
    else {
        return false;
    };
    let target = push
        .node("callee")
        .and_then(|callee| callee.node("object"))
        .filter(|target| target.is("Identifier"));
    let Some(target) = target else { return false };
    let variable = target
        .name()
        .and_then(|name| scopes.variable_by_name(&name, target.start()));
    only_combined(scopes, variable, is_push_target)
}

/// `isUnexecutedBuilder`.
pub fn is_unexecuted_builder(scopes: &Scopes, call: Node) -> bool {
    let Some(method) = call_view(call).and_then(|view| view.method) else {
        return false;
    };
    let fragment = FRAGMENT_BUILDERS.contains(&method.as_str());
    let chained = !outer_calls(call).is_empty() || !inner_calls(call).is_empty();
    if !(chained || fragment) {
        return false;
    }
    let execution = execution_of(scopes, call);
    execution == Execution::Unexecuted || (execution == Execution::Unknown && fragment)
}
