//! `no-sync-node-api-in-async`: a synchronous Node API called inside an async function or a request handler.
//! Ported from `no-sync-node-api-in-async.mts`.
use super::contexts::{
    HandlerFacts, enclosing_context, is_directly_in, is_request_handler, is_startup_function, is_worker_branch,
};
use super::families::{FAMILIES, FRAMEWORK_MODULES, FamilyBindings, NEST_MODULES, WORKER_MODULES};
use super::fixes::sync_fs_fix;
use super::followed::helpers::{is_kept_in_place, reached_from_handler};
use super::followed::typed::framework_types;
use super::handlers::{framework_names, route_handlers};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::module_values::{Bindings, bindings_of, imported_function, is_module_value};
use crate::typescript::rules::security_values::{defs, member_name, unwrapped, variable_of};
use crate::typescript::rules::support::fixes::Fixes;
use crate::typescript::rules::support::scope::{DefKind, ScopeKind, Scopes};
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-sync-node-api-in-async";
const WORKER_SCRIPT_BINDINGS: &[&str] = &["parentPort", "workerData"];
const WORKER_SCRIPT_MEMBERS: &[&str] = &[".parentPort", ".workerData"];
const CALLBACK_ADVICE: &str = "a loop in place of the synchronous callback (or `Promise.all` over `map` with an async callback), because `await` cannot go inside it, and then ";

fn is_worker_script(bindings: &Bindings, text: &str) -> bool {
    if bindings
        .named
        .values()
        .any(|name| WORKER_SCRIPT_BINDINGS.contains(&name.as_str()))
    {
        return true;
    }
    !bindings.namespaces.is_empty()
        && WORKER_SCRIPT_MEMBERS.iter().any(|member| {
            text.match_indices(member).any(|(at, _)| {
                !text[at + member.len()..].starts_with(|next: char| next.is_ascii_alphanumeric() || next == '_')
            })
        })
}

fn root_identifier(node: Node) -> Option<Node> {
    let mut current = unwrapped(node);
    while current.is("MemberExpression") {
        current = unwrapped(current.node("object")?);
    }
    current.is("Identifier").then_some(current)
}

fn is_shadowed(scopes: &Scopes, callee: Node) -> bool {
    let Some(root) = root_identifier(callee) else {
        return false;
    };
    let Some(variable) = variable_of(scopes, root) else {
        return false;
    };
    if scopes
        .scope_of(variable)
        .is_some_and(|(kind, _)| matches!(kind, ScopeKind::Module | ScopeKind::Global))
    {
        return false;
    }
    let definitions = defs(scopes, root);
    definitions
        .first()
        .is_none_or(|definition| definition.kind != DefKind::Variable || definition.node.node("init").is_none())
}

fn without_native(callee: Node) -> Node {
    let target = unwrapped(callee);
    if target.is("MemberExpression") && member_name(target).as_deref() == Some("native") {
        target.node("object").unwrap_or(target)
    } else {
        target
    }
}

fn called_name<'v>(scopes: &Scopes<'_, 'v>, callee: Node<'v>, bindings: &Bindings) -> Option<String> {
    imported_function(scopes, callee, bindings).or_else(|| {
        (callee.is("MemberExpression")
            && callee.flag("computed")
            && is_module_value(scopes, callee.node("object"), bindings))
        .then(|| member_name(callee))
        .flatten()
    })
}

fn sync_call<'v>(
    scopes: &Scopes<'_, 'v>,
    families: &'v [FamilyBindings],
    call: Node<'v>,
) -> Option<(String, &'v FamilyBindings)> {
    let callee = without_native(call.node("callee")?);
    if is_shadowed(scopes, callee) {
        return None;
    }
    families.iter().find_map(|entry| {
        let name = called_name(scopes, callee, &entry.bindings)?;
        entry.family.matches(&name).then_some((name, entry))
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let program = view.program();
    let worker_bindings = bindings_of(program, WORKER_MODULES);
    if is_worker_script(&worker_bindings, text) || crate::typescript::hashbang(text).is_some() {
        return;
    }
    let families: Vec<FamilyBindings> = FAMILIES
        .iter()
        .map(|family| FamilyBindings {
            family,
            bindings: bindings_of(program, family.modules),
        })
        .collect();
    let calls: Vec<Node> = view.nodes().filter(|node| node.is("CallExpression")).collect();
    let candidates: Vec<(Node, String, &FamilyBindings)> = calls
        .iter()
        .filter_map(|call| sync_call(scopes, &families, *call).map(|(name, entry)| (*call, name, entry)))
        .collect();
    if candidates.is_empty() {
        return;
    }
    let frameworks = framework_names(program, &bindings_of(program, FRAMEWORK_MODULES));
    let nest_bindings = bindings_of(program, NEST_MODULES);
    let handlers = route_handlers(scopes, &calls, &frameworks);
    let env = Env { scopes, source: text };
    let mut found = Vec::new();
    let types = framework_types(program);
    let facts = HandlerFacts {
        handlers: &handlers,
        nest_bindings: &nest_bindings,
        types: &types,
    };
    let blocked = |node| {
        let enclosing = enclosing_context(node, &facts)?;
        let kept = is_kept_in_place(node)
            && node.ancestors().any(|ancestor| {
                crate::typescript::rules::react::is_function(ancestor) && is_request_handler(ancestor, &facts)
            });
        let skipped = kept
            || is_worker_branch(node, &worker_bindings)
            || (enclosing.is_async && is_startup_function(env, enclosing.function));
        (!skipped).then_some(enclosing)
    };
    for (node, name, entry) in candidates {
        let direct = blocked(node);
        let fixes = match &direct {
            Some(enclosing) if enclosing.is_async => sync_fs_fix(context, node, enclosing.function),
            _ => Fixes::default(),
        };
        let reached = || {
            let ignored = |call| is_worker_branch(call, &worker_bindings);
            reached_from_handler(env, node, &facts, ignored).filter(|_| !is_worker_branch(node, &worker_bindings))
        };
        let Some(enclosing) = direct.or_else(reached) else {
            continue;
        };
        let alternative = entry.family.alternative(&name);
        let alternative = if is_directly_in(node, enclosing.function) {
            alternative
        } else {
            format!("{CALLBACK_ADVICE}{alternative}")
        };
        let place = if enclosing.is_async {
            "an async function"
        } else {
            "a request handler"
        };
        let message = format!(
            "`{name}` blocks the event loop inside {place}, so every other request and task waits until it returns. Use {alternative}."
        );
        found.push((node, message, fixes));
    }
    for (node, message, fixes) in found {
        context.report_fixing(RULE, (node.start(), Some(node.end())), message, &fixes);
    }
}
