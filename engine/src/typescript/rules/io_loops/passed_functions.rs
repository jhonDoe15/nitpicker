//! `passed-functions.mts`: a function passed by its name to `map`, `flatMap` or `forEach`, which runs once per item.
use super::exemptions::is_concurrent_batch;
use super::parts::lists::holds_parts;
use crate::typescript::rules::collections::loops::is_iteration_callback;
use crate::typescript::rules::effects::summaries::{State, referenced_function};
use crate::typescript::rules::effects::tags::Effects;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::loop_repeats::built_queries::is_query_builder;
use crate::typescript::rules::loop_repeats::names::name_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::rules::writes::no_retry_without_idempotency::{compiler_node, is_bind_call};
use crate::typescript::types::tables::type_flags;
use std::cell::RefCell;

const PER_ITEM_METHODS: [&str; 3] = ["map", "flatMap", "forEach"];

pub struct Passed<'v> {
    pub node: Node<'v>,
    pub effects: Effects,
    pub concurrent: bool,
}

/// The argument of a per-item method that names a function, with what the method iterates.
fn named_argument(call: Node) -> Option<(Node, Node)> {
    let callee = call
        .node("callee")
        .filter(|callee| call.is("CallExpression") && callee.is("MemberExpression"))?;
    let method = name_of(callee.node("property"))?;
    let argument = call.nodes("arguments").first().copied()?;
    let named = argument.is("Identifier") || argument.is("MemberExpression") || is_bind_call(argument);
    (PER_ITEM_METHODS.contains(&method.as_str()) && named).then_some((argument, callee.node("object")?))
}

fn target_of(argument: Node) -> Option<Node> {
    if is_bind_call(argument) {
        argument.node("callee")?.node("object")
    } else {
        Some(argument)
    }
}

/// `takesParts`: the function takes a list, or a part made by a chunk helper that isn't a piece of text.
fn takes_parts(types: &mut Types, scopes: &Scopes, function: &At, iterated: Node) -> Option<bool> {
    let parameters = function.listed("parameters");
    let Some(name) = parameters.first().and_then(|parameter| parameter.child("name")) else {
        return Some(false);
    };
    let found = types.type_of(&name.handle())?;
    let kind = types.non_nullable(&found)?;
    let members = if kind.flags & type_flags::UNION == 0 {
        vec![kind.clone()]
    } else {
        types.parts(&kind).as_ref().clone()
    };
    let is_text = members.iter().all(|member| member.flags & type_flags::STRING_LIKE != 0);
    Some(members.iter().all(|member| types.is_array_type(member)) || (!is_text && holds_parts(scopes, iterated)))
}

/// `passedFunction`; `None` when the compiler refused.
pub fn passed_function<'v>(
    types: &RefCell<Types>,
    scopes: &Scopes<'_, 'v>,
    state: &mut State,
    text: &str,
    call: Node<'v>,
) -> Option<Option<Passed<'v>>> {
    let Some((node, iterated)) = named_argument(call) else {
        return Some(None);
    };
    let Some(target) = target_of(node) else {
        return Some(None);
    };
    if !is_iteration_callback(types, node)? {
        return Some(None);
    }
    let mut types = types.borrow_mut();
    let compiler = compiler_node(&mut types, target)?;
    let Some(function) = referenced_function(&mut types, &compiler) else {
        return Some(None);
    };
    let name = &text[target.start() as usize..target.end() as usize];
    let effects = state.reference_effects(&mut types, &compiler, name);
    if effects.is_empty() || takes_parts(&mut types, scopes, &function, iterated)? {
        return Some(None);
    }
    let concurrent = is_concurrent_batch(scopes, node);
    let result = types.declared_return_type(&function.handle()).filter(|_| !concurrent);
    if result.is_some_and(|result| is_query_builder(&mut types, &result)) {
        return Some(None);
    }
    Some(Some(Passed {
        node,
        effects,
        concurrent,
    }))
}
