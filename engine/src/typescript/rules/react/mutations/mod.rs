//! react-mutation-drops-failure: a mutation whose success is handled and whose failure is dropped.
mod bindings;
mod hook_definitions;
mod options;

use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::testing_library::nodes::string_literal;
use bindings::{Mutation, Trigger, mutation_binding};
use hook_definitions::project_hook_lacks_failure_handler;
use options::{Options, read_options};
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "react-mutation-drops-failure";
const USE_MUTATION: &str = "useMutation";
/// The project-wide `MutationCache` `onError` exemption is answered by the caller through this condition.
const CENTRAL_HANDLER: &str = "no-central-mutation-handler";
const MESSAGE: &str = "This mutation reports success but drops failures: pass `onError` (`onError: (error) => toast.error(error.message)`), `throwOnError`, or show `error` / `isError` from the mutation. An exception fits when `MutationCache` `onError` is set for every mutation.";

static HOOK_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^use[A-Z][A-Za-z0-9]*$").expect("pattern"));
static OPTIONS_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)opt|config|handlers|callbacks").expect("pattern"));

fn imported_from(scopes: &Scopes, callee: Node) -> Option<String> {
    let definitions = scopes.defs(scopes.declared_named(callee)?);
    let [only] = definitions.as_slice() else { return None };
    let declaration = only.node.parent().filter(|parent| parent.is("ImportDeclaration"))?;
    (only.kind == DefKind::ImportBinding)
        .then(|| string_literal(declaration.node("source")))
        .flatten()
}

fn is_mutation_hook(scopes: &Scopes, callee: Node, filename: &str) -> bool {
    if callee.is("MemberExpression") {
        return !callee.flag("computed")
            && callee.node("property").and_then(|property| property.name()).as_deref() == Some(USE_MUTATION);
    }
    let Some(name) = callee
        .name()
        .filter(|name| callee.is("Identifier") && HOOK_NAME.is_match(name))
    else {
        return false;
    };
    if name == USE_MUTATION {
        return true;
    }
    imported_from(scopes, callee).is_some_and(|source| project_hook_lacks_failure_handler(&source, filename, &name))
}

fn handles_rejection(call: Node) -> bool {
    if let Some(chained) = call
        .parent()
        .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(call))
    {
        return matches!(
            chained.node("property").and_then(|property| property.name()).as_deref(),
            Some("catch" | "then")
        );
    }
    let mut child = call;
    for parent in call.ancestors() {
        if parent.is("TryStatement") && parent.node("block") == Some(child) && parent.node("handler").is_some() {
            return true;
        }
        if matches!(
            parent.kind(),
            "ArrowFunctionExpression" | "FunctionDeclaration" | "FunctionExpression"
        ) {
            return false;
        }
        child = parent;
    }
    false
}

/// The `await` and `void` wrappers around a call, outermost last.
fn wrapper_parent(link: Node) -> Option<Node> {
    link.parent().filter(|parent| {
        parent.is("AwaitExpression")
            || (parent.is("UnaryExpression") && parent.text("operator").as_deref() == Some("void"))
    })
}

fn result_is_dropped(call: Node) -> bool {
    let mut node = call;
    while let Some(wrapper) = wrapper_parent(node) {
        node = wrapper;
    }
    node.parent()
        .is_some_and(|parent| parent.is("ExpressionStatement") || (node != call && parent.is("VariableDeclarator")))
}

fn hook_options_of(hook: Node) -> Options {
    let arguments = hook.nodes("arguments");
    let callee = hook.node("callee");
    if callee.is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some(USE_MUTATION)) {
        return read_options(arguments.first().copied());
    }
    let objects: Vec<Node> = arguments
        .iter()
        .copied()
        .filter(|each| each.is("ObjectExpression"))
        .collect();
    let opaque = arguments.iter().any(|each| {
        each.is("SpreadElement")
            || (each.is("Identifier") && each.name().is_some_and(|name| OPTIONS_NAME.is_match(&name)))
    });
    if opaque || objects.len() > 1 {
        Options::Unknown
    } else {
        read_options(objects.first().copied())
    }
}

fn report(context: &mut Context, node: Node) {
    context.report_when(
        RULE,
        node.start(),
        Some(node.end()),
        MESSAGE.to_string(),
        vec![(CENTRAL_HANDLER.into(), String::new())],
    );
}

fn report_mutation(context: &mut Context, mutation: &Mutation) {
    let hook_options = hook_options_of(mutation.hook);
    let Options::Handlers {
        success: hook_success,
        failure: hook_failure,
    } = hook_options
    else {
        return;
    };
    if hook_failure {
        return;
    }
    let mut calls = Vec::new();
    for (trigger, kind) in &mutation.triggers {
        let Some(call) = trigger
            .parent()
            .filter(|parent| parent.is("CallExpression") && parent.node("callee") == Some(*trigger))
        else {
            continue;
        };
        calls.push((call, *kind, read_options(call.nodes("arguments").get(1).copied())));
    }
    if calls.iter().any(|(_, _, options)| *options == Options::Unknown) {
        return;
    }
    let usable: Vec<&(Node, Trigger, Options)> = calls
        .iter()
        .filter(|(call, kind, options)| {
            matches!(options, Options::Handlers { failure: false, .. })
                && (*kind == Trigger::Mutate || (result_is_dropped(*call) && !handles_rejection(*call)))
        })
        .collect();
    if hook_success && !mutation.loose_uses && usable.len() == calls.len() {
        report(context, mutation.hook);
        return;
    }
    for (call, _, options) in usable {
        if matches!(options, Options::Handlers { success: true, .. }) {
            report(context, *call);
        }
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let filename = context.file.path;
    let mut mutations = Vec::new();
    for declarator in view.nodes().filter(|node| node.is("VariableDeclarator")) {
        let Some(init) = declarator.node("init").filter(|init| init.is("CallExpression")) else {
            continue;
        };
        if !init
            .node("callee")
            .is_some_and(|callee| is_mutation_hook(scopes, callee, filename))
        {
            continue;
        }
        mutations.extend(mutation_binding(scopes, declarator, init));
    }
    for mutation in mutations
        .iter()
        .filter(|mutation| !mutation.failure_read && !mutation.triggers.is_empty())
    {
        report_mutation(context, mutation);
    }
}
