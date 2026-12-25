//! `react-no-uncached-use-promise`: `use` given a promise created during the same render.
use super::fresh_promises::{Lookup, fresh_promise};
use crate::typescript::rules::Context;
use crate::typescript::rules::react::{defs_of, enclosing_function, hook_name, own_nodes};
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const RULE: &str = "react-no-uncached-use-promise";
const ON_CLIENT: &str = "renders-on-client";
const CLIENT_HOOKS: [&str; 13] = [
    "useState",
    "useReducer",
    "useEffect",
    "useLayoutEffect",
    "useInsertionEffect",
    "useRef",
    "useContext",
    "useSyncExternalStore",
    "useTransition",
    "useDeferredValue",
    "useOptimistic",
    "useActionState",
    "useImperativeHandle",
];

fn message(source: &str) -> String {
    format!(
        "{source} a new promise on every render, so `use` suspends again each time one settles: the component \
         never finishes rendering or repeats the request. Create the promise outside render: pass it in as a prop \
         (from a parent, a loader or a Server Component), wrap the function in `cache`, or read it through a data \
         library."
    )
}

fn is_react_use(scopes: &Scopes, callee: Node) -> bool {
    let imported = !callee.is("Identifier") || defs_of(scopes, callee).is_some_and(|found| !found.is_empty());
    imported && hook_name(scopes, callee).as_deref() == Some("use")
}

fn has_client_directive(program: Node) -> bool {
    program.nodes("body").into_iter().any(|statement| {
        statement.is("ExpressionStatement") && statement.text("directive").as_deref() == Some("use client")
    })
}

fn calls_client_hook(scopes: &Scopes, function: Node) -> bool {
    let Some(body) = function.node("body") else {
        return false;
    };
    own_nodes(body).into_iter().any(|node| {
        let callee = node.node("callee").filter(|_| node.is("CallExpression"));
        callee
            .and_then(|callee| hook_name(scopes, callee))
            .is_some_and(|name| CLIENT_HOOKS.contains(&name.as_str()))
    })
}

fn render_constant<'s>(scopes: &Scopes<'_, 's>, argument: Node<'s>, function: Node<'s>) -> Node<'s> {
    let definition = argument
        .is("Identifier")
        .then(|| defs(scopes, argument).into_iter().next())
        .flatten();
    let init = definition.and_then(|definition| {
        let constant = definition.node.parent().and_then(|list| list.text("kind")).as_deref() == Some("const");
        let local = enclosing_function(definition.node) == Some(function);
        let variable = definition.kind == DefKind::Variable;
        (variable && constant && local)
            .then(|| definition.node.node("init"))
            .flatten()
    });
    init.unwrap_or(argument)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let lookup = Lookup {
        scopes,
        filename: context.file.path,
    };
    let directive = has_client_directive(view.program());
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(argument) = node.list("arguments").first().copied().flatten() else {
            continue;
        };
        let Some(function) = enclosing_function(node).filter(|function| !function.flag("async")) else {
            continue;
        };
        if !node.node("callee").is_some_and(|callee| is_react_use(scopes, callee)) {
            continue;
        }
        let Some(source) = fresh_promise(&lookup, render_constant(scopes, argument, function)) else {
            continue;
        };
        let (start, end) = (node.start(), Some(node.end()));
        if directive || calls_client_hook(scopes, function) {
            context.report_range(RULE, start, end, message(&source));
        } else {
            context.report_when(
                RULE,
                start,
                end,
                message(&source),
                vec![(ON_CLIENT.into(), String::new())],
            );
        }
    }
}
