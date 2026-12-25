//! `reusable-object-per-call`: an `Intl` formatter, an Ajv instance, a schema or a template built again on every
//! call. Ported
//! from `reuse/reusable-object-per-call.mts`.
mod constants;
mod fixed_values;
mod hoist;
mod kinds;
mod per_call;
mod repeats;

use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::support::fixes::Fixes;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use constants::{constant_arguments, constant_list, uses_default_locale};
use fixed_values::built_per_call::{built_per_call, libraries_of};
use fixed_values::locale_per_item::locale_per_item;
use hoist::hoist_formatter_fix;
use kinds::{INTL_PREFIX, shared_type};
use per_call::{member_of, per_call, variable_of};
use repeats::schema_places::{built_repeatedly, handler_facts};
use std::borrow::Cow;

const RULE: &str = "reusable-object-per-call";
const SCHEMA_USES: [&str; 4] = ["compile", "validate", "compileAsync", "validateSchema"];

const PER_CALL: &str = "Build `{type}` once and reuse it: with fixed options it is safe to share, and building it loads locale data or compiles schemas on every call. Keep it in a module-level constant or a class field, or cache it by the value that varies.";
const BUILT_PER_CALL: &str =
    "`{type}` is built again on every call from parts that never change. Keep it in a constant of the module.";
const LOCALE_PER_ITEM: &str = "`{method}` with options builds a new `{formatter}` for every element, which costs far more than formatting. Build one `{formatter}` before the loop, or as a constant when the locale is fixed, and use it for every element.";
const CACHE_VALIDATOR: &str = "Do not share one `{type}` here: the schema changes per call, so a shared instance would keep every schema it compiles forever and reject a repeated `$id`. Cache the compiled validator by the schema or its key, and build `{type}` once next to that cache.";

fn used_through<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Vec<Node<'v>> {
    if let Some(direct) = member_of(node) {
        return vec![direct];
    }
    let Some(parent) = node.parent().filter(|parent| parent.is("VariableDeclarator")) else {
        return Vec::new();
    };
    let Some(id) = parent.node("id").filter(|id| id.is("Identifier")) else {
        return Vec::new();
    };
    let Some(symbol) = variable_of(scopes, id) else {
        return Vec::new();
    };
    scopes
        .references(symbol)
        .into_iter()
        .filter(|reference| reference.identifier != id)
        .filter_map(|reference| member_of(reference.identifier))
        .collect()
}

fn property_name(member: Node) -> Option<String> {
    member
        .node("property")
        .and_then(|property| property.name())
        .map(Cow::into_owned)
}

fn only_reads_options(scopes: &Scopes, node: Node) -> bool {
    let members = used_through(scopes, node);
    !members.is_empty()
        && members
            .iter()
            .all(|member| property_name(*member).as_deref() == Some("resolvedOptions"))
}

fn varying_schema(scopes: &Scopes, node: Node) -> bool {
    used_through(scopes, node).into_iter().any(|member| {
        let schema = member
            .parent()
            .filter(|parent| parent.is("CallExpression"))
            .and_then(|parent| parent.nodes("arguments").into_iter().next());
        property_name(member).is_some_and(|name| SCHEMA_USES.contains(&name.as_str()))
            && schema.is_some_and(|schema| !constant_list(scopes, &[Some(schema)]))
    })
}

fn reportable(scopes: &Scopes, node: Node, intl: bool) -> bool {
    constant_arguments(scopes, node)
        && !(intl && (uses_default_locale(scopes, node) || only_reads_options(scopes, node)))
        && per_call(scopes, node)
}

pub fn reusable_object_per_call(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let libraries = libraries_of(view.program());
    let mut calls = Vec::new();
    let mut schemas = Vec::new();
    for node in view
        .nodes()
        .filter(|node| node.is("NewExpression") || node.is("CallExpression"))
    {
        match built_per_call(env, &libraries, node) {
            Some("z.object") => schemas.push(node),
            Some(built) => found.push((node, BUILT_PER_CALL.replace("{type}", built), Fixes::default())),
            None => {}
        }
        let call = Some(node).filter(|node| node.is("CallExpression"));
        calls.extend(call);
        if let Some((method, formatter)) = call.and_then(|call| locale_per_item(env, call)) {
            found.push((
                node,
                LOCALE_PER_ITEM
                    .replace("{method}", &method)
                    .replace("{formatter}", formatter),
                Fixes::default(),
            ));
        }
        let Some(shared) = shared_type(scopes, node) else {
            continue;
        };
        let intl = shared.starts_with(INTL_PREFIX);
        if !reportable(scopes, node, intl) {
            continue;
        }
        let template = if intl || !varying_schema(scopes, node) {
            PER_CALL
        } else {
            CACHE_VALIDATOR
        };
        let fixes = if intl {
            hoist_formatter_fix(context, node)
        } else {
            Fixes::default()
        };
        found.push((node, template.replace("{type}", &shared), fixes));
    }
    if !schemas.is_empty() {
        let facts = handler_facts(env, view.program(), &calls);
        for node in schemas
            .into_iter()
            .filter(|node| built_repeatedly(env, view.program(), *node, &facts))
        {
            found.push((node, BUILT_PER_CALL.replace("{type}", "z.object"), Fixes::default()));
        }
    }
    for (node, message, fixes) in found {
        context.report_fixing(RULE, (node.start(), Some(node.end())), message, &fixes);
    }
}
