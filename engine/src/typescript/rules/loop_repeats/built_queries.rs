//! `built-queries.mts`: a helper that only builds a query: what it gives back is extended or run somewhere else.
use super::chains::{Execution, chain_top, execution_of, outer_calls, stored_in};
use super::names::{callee_name, is_function, name_of};
use crate::typescript::rules::effects::callees::declarations::declaration_package;
use crate::typescript::rules::effects::packages::is_builder_package;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::held_scopes::owners::compiler_call;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use std::cell::RefCell;

const FOLDS: [&str; 2] = ["reduce", "reduceRight"];

/// `isQueryBuilder`: a type of a query builder that can be awaited, so that nothing runs until it is.
pub fn is_query_builder(types: &mut Types, kind: &Type) -> bool {
    let Some(apparent) = types.apparent(kind) else {
        return false;
    };
    let Some(then) = types.property(&apparent, "then") else {
        return false;
    };
    [Some(then), types.symbol(&apparent)]
        .into_iter()
        .flatten()
        .any(|symbol| {
            let declaration = symbol.declarations.first().and_then(|first| At::of(types, first));
            let package = declaration.and_then(|declaration| declaration_package(types, &declaration));
            package.is_some_and(|package| is_builder_package(&package))
        })
}

/// `callbackHost`: the method call whose callback gives the chain back, and whether that callback is async.
fn callback_host(call: Node) -> Option<(Node, bool)> {
    let top = chain_top(call);
    let function = top.ancestors().find(|ancestor| is_function(*ancestor))?;
    let results = top
        .parent()
        .is_some_and(|parent| parent == function || parent.is("ReturnStatement"));
    let host = function.parent().filter(|host| results && host.is("CallExpression"))?;
    host.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    Some((host, function.flag("async")))
}

fn is_folded(call: Node) -> bool {
    let method = callback_host(call)
        .and_then(|(host, _)| host.node("callee"))
        .and_then(|callee| name_of(callee.node("property")));
    method.is_some_and(|method| FOLDS.contains(&method.as_str()))
}

/// `isNeverRun`: the queries a callback builds are dropped, or only counted.
fn is_never_run(scopes: &Scopes, call: Node) -> bool {
    let Some((host, false)) = callback_host(call) else {
        return false;
    };
    if chain_top(host)
        .parent()
        .is_some_and(|parent| parent.is("ExpressionStatement"))
    {
        return true;
    }
    let Some(variable) = stored_in(scopes, host) else {
        return false;
    };
    scopes
        .references(variable)
        .into_iter()
        .filter(|each| each.read)
        .all(|each| {
            let parent = each.identifier.parent().filter(|parent| parent.is("MemberExpression"));
            callee_name(parent) == "length"
        })
}

fn only_extended(scopes: &Scopes, call: Node) -> bool {
    let Some(variable) = stored_in(scopes, call) else {
        return false;
    };
    let reads: Vec<Node> = scopes
        .references(variable)
        .into_iter()
        .filter(|each| each.read)
        .map(|each| each.identifier)
        .collect();
    let extended = |read: &Node| {
        read.parent().is_some_and(|parent| parent.is("MemberExpression")) && !outer_calls(*read).is_empty()
    };
    reads.iter().any(|read| call.contains(*read)) || (!reads.is_empty() && reads.iter().all(extended))
}

/// `onlyBuildsQuery`; `None` when the compiler refused.
pub fn only_builds_query(types: &RefCell<Types>, scopes: &Scopes, call: Node) -> Option<bool> {
    let quiet = is_folded(call)
        || is_never_run(scopes, call)
        || only_extended(scopes, call)
        || execution_of(scopes, call) == Execution::Unexecuted;
    if !quiet {
        return Some(false);
    }
    let mut types = types.borrow_mut();
    if !types.asks_types() {
        return Some(false);
    }
    let compiler = compiler_call(&mut types, call)?;
    let Some(kind) = types.type_of(&compiler.handle()) else {
        return Some(false);
    };
    Some(is_query_builder(&mut types, &kind))
}
