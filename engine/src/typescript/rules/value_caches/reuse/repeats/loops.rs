//! `repeats/loops.mts`: the loop, list callback or comparator that runs a place once per element.
use super::short_lists::{is_short_count, is_short_list};
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::react::is_function;
use crate::typescript::rules::runtime::processes::resolve::symbol_references;
use crate::typescript::rules::runtime::sync_apis::contexts::bound_variable;
use crate::typescript::rules::security_values::member_name;
use crate::typescript::rules::support::view::Node;

const ITERATIONS: [&str; 12] = [
    "map",
    "flatMap",
    "forEach",
    "filter",
    "reduce",
    "reduceRight",
    "some",
    "every",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
];
const SORTS: [&str; 2] = ["sort", "toSorted"];
const LOOPS: [&str; 5] = [
    "ForStatement",
    "ForOfStatement",
    "ForInStatement",
    "WhileStatement",
    "DoWhileStatement",
];

pub struct Repeater<'v> {
    pub scope: Node<'v>,
    pub entry: Node<'v>,
}

fn iterated_by<'v>(env: Env<'_, '_, 'v>, function: Node<'v>) -> bool {
    let Some(call) = function.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    let (Some(method), Some(object)) = (member_name(callee), callee.node("object")) else {
        return false;
    };
    let arguments = call.list("arguments");
    if method == "from" && object.is("Identifier") && object.name().as_deref() == Some("Array") {
        return arguments.get(1).copied().flatten() == Some(function) && !is_short_list(env.scopes, call);
    }
    arguments.first().copied().flatten() == Some(function)
        && (SORTS.contains(&method.as_str()) || ITERATIONS.contains(&method.as_str()))
        && !is_short_list(env.scopes, object)
}

fn sort_of<'v>(env: Env<'_, '_, 'v>, function: Node<'v>) -> Option<Node<'v>> {
    let variable = bound_variable(env, function)?;
    symbol_references(env, function, variable)
        .into_iter()
        .find_map(|reference| {
            let identifier = reference.identifier;
            identifier.parent().filter(|call| {
                call.is("CallExpression")
                    && call.node("callee").is_some_and(|callee| {
                        callee.is("MemberExpression")
                            && member_name(callee).is_some_and(|name| SORTS.contains(&name.as_str()))
                    })
                    && call.list("arguments").first().copied().flatten() == Some(identifier)
            })
        })
}

fn loops_over<'v>(env: Env<'_, '_, 'v>, looped: Node<'v>, child: Node<'v>) -> bool {
    match looped.kind() {
        "ForOfStatement" => {
            looped.node("body") == Some(child)
                && !looped.node("right").is_some_and(|list| is_short_list(env.scopes, list))
        }
        "ForInStatement" => looped.node("body") == Some(child),
        "ForStatement" => looped.node("init") != Some(child) && !is_short_count(env.scopes, looped),
        _ => true,
    }
}

pub fn repeater_of<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> Option<Repeater<'v>> {
    let mut child = node;
    let mut repeater = None;
    let mut leaves = false;
    for current in node.ancestors() {
        if !leaves && LOOPS.contains(&current.kind()) && loops_over(env, current, child) {
            repeater = Some(Repeater {
                scope: current,
                entry: current,
            });
        }
        leaves |= matches!(current.kind(), "ReturnStatement" | "ThrowStatement");
        if is_function(current) {
            let entry = if iterated_by(env, current) {
                current.parent()
            } else {
                sort_of(env, current)
            };
            let Some(entry) = entry else { return repeater };
            repeater = Some(Repeater { scope: current, entry });
            leaves = false;
        }
        child = current;
    }
    repeater
}
