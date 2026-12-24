//! `built-queries.mts`: a helper that only builds a query: what it gives back is extended or run somewhere else.
use super::chains::{Execution, chain_top, execution_of, outer_calls, stored_in};
use super::names::{is_function, name_of};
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
    let Some(apparent) = types.apparent(kind) else { return false };
    let Some(then) = types.property(&apparent, "then") else { return false };
    [Some(then), types.symbol(&apparent)].into_iter().flatten().any(|symbol| {
        let declaration = symbol.declarations.first().and_then(|first| At::of(types, first));
        let package = declaration.and_then(|declaration| declaration_package(types, &declaration));
        package.is_some_and(|package| is_builder_package(&package))
    })
}

fn is_folded(call: Node) -> bool {
    let top = chain_top(call);
    let Some(function) = top.ancestors().find(|ancestor| is_function(*ancestor)) else { return false };
    let results = top.parent().is_some_and(|parent| parent == function || parent.is("ReturnStatement"));
    let callee = function.parent().filter(|host| host.is("CallExpression")).and_then(|host| host.node("callee"));
    let method =
        callee.filter(|callee| callee.is("MemberExpression")).and_then(|callee| name_of(callee.node("property")));
    results && method.is_some_and(|method| FOLDS.contains(&method.as_str()))
}

fn only_extended(scopes: &Scopes, call: Node) -> bool {
    let Some(variable) = stored_in(scopes, call) else { return false };
    let reads: Vec<Node> =
        scopes.references(variable).into_iter().filter(|each| each.read).map(|each| each.identifier).collect();
    let extended = |read: &Node| {
        read.parent().is_some_and(|parent| parent.is("MemberExpression")) && !outer_calls(*read).is_empty()
    };
    reads.iter().any(|read| call.contains(*read)) || (!reads.is_empty() && reads.iter().all(extended))
}

/// `onlyBuildsQuery`; `None` when the compiler refused.
pub fn only_builds_query(types: &RefCell<Types>, scopes: &Scopes, call: Node) -> Option<bool> {
    let quiet = is_folded(call) || only_extended(scopes, call) || execution_of(scopes, call) == Execution::Unexecuted;
    if !quiet {
        return Some(false);
    }
    let mut types = types.borrow_mut();
    let compiler = compiler_call(&mut types, call)?;
    let Some(kind) = types.type_of(&compiler.handle()) else { return Some(false) };
    Some(is_query_builder(&mut types, &kind))
}
