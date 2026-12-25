//! `repeats/schema-places.mts`: the places where the file shows that a schema is built again.
use super::loops::repeater_of;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::module_values::Bindings;
use crate::typescript::rules::module_values::bindings_of;
use crate::typescript::rules::react::is_function;
use crate::typescript::rules::runtime::sync_apis::contexts::{HandlerFacts, is_request_handler};
use crate::typescript::rules::runtime::sync_apis::families::{FRAMEWORK_MODULES, NEST_MODULES};
use crate::typescript::rules::runtime::sync_apis::followed::helpers::reached_from_handler;
use crate::typescript::rules::runtime::sync_apis::followed::typed::{FrameworkTypes, framework_types};
use crate::typescript::rules::runtime::sync_apis::handlers::{framework_names, route_handlers};
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;
use std::collections::HashSet;

const WRAPPERS: [&str; 2] = ["memo", "forwardRef"];

pub struct Handlers {
    handlers: HashSet<u32>,
    nest_bindings: Bindings,
    types: FrameworkTypes,
}

pub fn handler_facts<'v>(env: Env<'_, '_, 'v>, program: Node<'v>, calls: &[Node<'v>]) -> Handlers {
    let frameworks = framework_names(program, &bindings_of(program, FRAMEWORK_MODULES));
    Handlers {
        handlers: route_handlers(env.scopes, calls, &frameworks),
        nest_bindings: bindings_of(program, NEST_MODULES),
        types: framework_types(program),
    }
}

fn is_hook_name(name: &str) -> bool {
    name.strip_prefix("use")
        .is_some_and(|rest| rest.starts_with(|next: char| next.is_ascii_uppercase() || next.is_ascii_digit()))
}

fn name_of_function(function: Node) -> Option<String> {
    if function.is("FunctionDeclaration") {
        return function.node("id")?.name().map(Cow::into_owned);
    }
    let mut holder = function.parent()?;
    while holder.is("CallExpression")
        && holder.node("callee").is_some_and(|callee| {
            callee.is("Identifier") && callee.name().is_some_and(|name| WRAPPERS.contains(&name.as_ref()))
        })
    {
        holder = holder.parent()?;
    }
    holder
        .node("id")
        .filter(|id| holder.is("VariableDeclarator") && id.is("Identifier"))?
        .name()
        .map(Cow::into_owned)
}

fn imports_react(program: Node) -> bool {
    program.nodes("body").into_iter().any(|statement| {
        statement.is("ImportDeclaration")
            && statement
                .node("source")
                .and_then(|source| source.text("value"))
                .as_deref()
                == Some("react")
    })
}

fn calls_hook(node: Node) -> bool {
    node.is("CallExpression")
        && node
            .node("callee")
            .is_some_and(|callee| callee.is("Identifier") && callee.name().is_some_and(|name| is_hook_name(&name)))
}

fn is_rendered(program: Node, function: Node) -> bool {
    let Some(name) = name_of_function(function) else {
        return false;
    };
    let Some(body) = function.node("body") else {
        return false;
    };
    let inside = || std::iter::once(body).chain(body.descendants());
    if is_hook_name(&name) {
        return imports_react(program) || inside().any(calls_hook);
    }
    name.starts_with(|first: char| first.is_ascii_uppercase())
        && inside().any(|node| matches!(node.kind(), "JSXElement" | "JSXFragment"))
}

pub fn built_repeatedly<'v>(env: Env<'_, '_, 'v>, program: Node<'v>, node: Node<'v>, found: &Handlers) -> bool {
    if repeater_of(env, node).is_some() {
        return true;
    }
    let facts = HandlerFacts {
        handlers: &found.handlers,
        nest_bindings: &found.nest_bindings,
        types: &found.types,
    };
    node.ancestors()
        .filter(|ancestor| is_function(*ancestor))
        .any(|function| is_request_handler(function, &facts) || is_rendered(program, function))
        || reached_from_handler(env, node, &facts, |_| false).is_some()
}
