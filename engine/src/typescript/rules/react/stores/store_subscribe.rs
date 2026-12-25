//! `react-no-unstable-store-subscribe`: `useSyncExternalStore` given a `subscribe` function created on every render
//! or a snapshot function that returns a new value on every call.
use super::fresh_values::{fresh_return, fresh_value, plain_expression};
use crate::typescript::rules::Context;
use crate::typescript::rules::react::variable_scope::variable_scope_block;
use crate::typescript::rules::react::{const_function_of, enclosing_function, hook_name, string_of};
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const RULE: &str = "react-no-unstable-store-subscribe";
const WITHOUT_COMPILER: &str = "without-react-compiler";
const HOOK: &str = "useSyncExternalStore";
const NEW_OBJECT: &str = "a new object from `new`";
const BUILT_IN_CLASSES: [&str; 7] = ["Map", "Set", "Date", "Array", "Object", "URL", "URLSearchParams"];
const SHIM_SOURCES: [&str; 2] = ["use-sync-external-store", "use-sync-external-store/shim"];
const RECREATED: &str = "This `subscribe` function is created again on every render, so `useSyncExternalStore` unsubscribes and subscribes again each time. Declare it outside the component, or wrap it in `useCallback` when it depends on props or state. An exception fits only when resubscribing on every render is intended.";

struct Bound<'s> {
    function: Node<'s>,
    per_render: bool,
}

fn is_callback(node: Node) -> bool {
    node.is("ArrowFunctionExpression") || node.is("FunctionExpression")
}

fn is_shim_hook(scopes: &Scopes, callee: Node) -> bool {
    if !callee.is("Identifier") {
        return false;
    }
    let Some(definition) = defs(scopes, callee)
        .into_iter()
        .find(|definition| definition.kind == DefKind::ImportBinding)
    else {
        return false;
    };
    let Some(declaration) = definition.node.parent().filter(|parent| parent.is("ImportDeclaration")) else {
        return false;
    };
    let source = declaration.node("source").and_then(string_of);
    let imported = definition
        .node
        .node("imported")
        .filter(|imported| imported.is("Identifier"));
    source.is_some_and(|source| SHIM_SOURCES.contains(&source.as_str()))
        && definition.node.is("ImportSpecifier")
        && imported.is_some_and(|imported| imported.name().as_deref() == Some(HOOK))
}

fn bound_function<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Bound<'s>> {
    let plain = plain_expression(node);
    if is_callback(plain) {
        return Some(Bound {
            function: plain,
            per_render: true,
        });
    }
    if !plain.is("Identifier") {
        return None;
    }
    let definitions = defs(scopes, plain);
    let [definition] = definitions.as_slice() else {
        return None;
    };
    let function = const_function_of(definition)?;
    Some(Bound {
        function,
        per_render: variable_scope_block(definition) == enclosing_function(node),
    })
}

fn is_built_in_new(scopes: &Scopes, node: Node) -> bool {
    let callee = node
        .node("callee")
        .filter(|callee| node.is("NewExpression") && callee.is("Identifier"));
    callee.is_some_and(|callee| {
        callee
            .name()
            .is_some_and(|name| BUILT_IN_CLASSES.contains(&name.as_ref()))
            && defs(scopes, callee).is_empty()
    })
}

fn fresh_snapshot(scopes: &Scopes, node: Node) -> Option<String> {
    let snapshot = bound_function(scopes, node)?;
    fresh_return(snapshot.function, |returned| {
        let plain = plain_expression(returned);
        if is_built_in_new(scopes, plain) {
            Some(NEW_OBJECT.to_string())
        } else {
            fresh_value(plain)
        }
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(callee) = call.node("callee") else { continue };
        let is_hook = hook_name(scopes, callee).as_deref() == Some(HOOK) || is_shim_hook(scopes, callee);
        if !is_hook {
            continue;
        }
        let arguments = call.list("arguments");
        let at = |index: usize| arguments.get(index).copied().flatten();
        if let Some(subscribe) = at(0)
            && let Some(bound) = bound_function(scopes, subscribe)
            && bound.per_render
            && !bound.function.list("params").is_empty()
        {
            found.push((subscribe, Some(WITHOUT_COMPILER), RECREATED.to_string()));
        }
        for snapshot in [at(1), at(2)].into_iter().flatten() {
            if let Some(what) = fresh_snapshot(scopes, snapshot) {
                found.push((snapshot, None, format!(
                    "This snapshot function returns {what} on every call. `useSyncExternalStore` compares snapshots \
                     with `Object.is`, so a value that is never the same twice renders in a loop (\"The result of \
                     getSnapshot should be cached\"). Return a value the store keeps and replaces only when it changes."
                )));
            }
        }
    }
    for (node, condition, text) in found {
        let conditions = condition
            .map(|kind| vec![(kind.to_string(), String::new())])
            .unwrap_or_default();
        context.report_when(RULE, node.start(), Some(node.end()), text, conditions);
    }
}
