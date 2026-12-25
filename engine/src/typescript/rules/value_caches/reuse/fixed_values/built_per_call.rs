//! `fixed-values/built-per-call.mts`: a schema or a template built from fixed parts on every call.
use super::super::constants::constant_arguments;
use super::super::per_call::{enclosing_function, in_catch, runs_once};
use super::fixed_expression::is_fixed_schema;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::module_values::{Bindings, bindings_of};
use crate::typescript::rules::react::is_function;
use crate::typescript::rules::runtime::sync_apis::contexts::is_startup_function;
use crate::typescript::rules::security_values::member_name;
use crate::typescript::rules::support::nodes::is_called;
use crate::typescript::rules::support::scope::{ScopeKind, Scopes};
use crate::typescript::rules::support::view::Node;
use std::collections::{HashMap, HashSet};

const SCHEMAS: [&str; 3] = ["object", "strictObject", "looseObject"];
const PARSES: [&str; 5] = ["parse", "safeParse", "parseAsync", "safeParseAsync", "spa"];
const RENDERS: [&str; 4] = ["render", "renderInline", "parse", "parseInline"];
const SETUPS: [&str; 4] = ["use", "enable", "disable", "set"];
const LIBRARY_FUNCTIONS: [(&str, &str, &str); 4] = [
    ("handlebars", "compile", "Handlebars.compile"),
    ("ejs", "compile", "ejs.compile"),
    ("lodash", "template", "_.template"),
    ("lodash-es", "template", "_.template"),
];
const DEFAULT_TEMPLATES: [&str; 3] = ["lodash/template", "lodash.template", "lodash-es/template"];

pub struct Libraries {
    zod: HashSet<String>,
    templates: HashMap<String, &'static str>,
    handlebars: Bindings,
    ejs: Bindings,
    lodash: Bindings,
    markdown: Bindings,
}

fn templates_of(program: Node) -> HashMap<String, &'static str> {
    let mut found = HashMap::new();
    for statement in program.nodes("body") {
        let Some(module) = statement
            .node("source")
            .filter(|_| statement.is("ImportDeclaration"))
            .and_then(|source| source.text("value"))
        else {
            continue;
        };
        for specifier in statement.nodes("specifiers") {
            let imported = specifier
                .node("imported")
                .filter(|_| specifier.is("ImportSpecifier"))
                .and_then(|imported| imported.name());
            let named = imported.and_then(|imported| {
                LIBRARY_FUNCTIONS
                    .iter()
                    .find(|(from, name, _)| *from == module.as_ref() && *name == imported.as_ref())
                    .map(|(_, _, kind)| *kind)
            });
            let whole = (specifier.is("ImportDefaultSpecifier") && DEFAULT_TEMPLATES.contains(&module.as_ref()))
                .then_some("_.template");
            if let (Some(kind), Some(local)) = (named.or(whole), specifier.node("local").and_then(|local| local.name()))
            {
                found.insert(local.into_owned(), kind);
            }
        }
    }
    found
}

pub fn libraries_of(program: Node) -> Libraries {
    let zod = bindings_of(program, &["zod", "zod/v3", "zod/v4"]);
    let mut names: HashSet<String> = zod.namespaces.iter().cloned().collect();
    names.extend(
        zod.named
            .iter()
            .filter(|(_, imported)| *imported == "z")
            .map(|(local, _)| local.clone()),
    );
    Libraries {
        zod: names,
        templates: templates_of(program),
        handlebars: bindings_of(program, &["handlebars"]),
        ejs: bindings_of(program, &["ejs"]),
        lodash: bindings_of(program, &["lodash", "lodash-es"]),
        markdown: bindings_of(program, &["markdown-it"]),
    }
}

fn owned_by(scopes: &Scopes, callee: Option<Node>, names: &HashSet<String>) -> bool {
    let Some(callee) = callee
        .filter(|callee| callee.is("Identifier") && callee.name().is_some_and(|name| names.contains(name.as_ref())))
    else {
        return false;
    };
    scopes
        .declared_named(callee)
        .and_then(|symbol| scopes.scope_of(symbol))
        .is_none_or(|(kind, _)| matches!(kind, ScopeKind::Module | ScopeKind::Global))
}

fn namespaced(scopes: &Scopes, callee: Option<Node>, bindings: &Bindings) -> bool {
    owned_by(scopes, callee, &bindings.namespaces.iter().cloned().collect())
}

fn template_type(scopes: &Scopes, libraries: &Libraries, node: Node) -> Option<&'static str> {
    let callee = node.node("callee")?;
    if node.is("NewExpression") {
        return namespaced(scopes, Some(callee), &libraries.markdown).then_some("MarkdownIt");
    }
    if callee.is("Identifier") {
        if namespaced(scopes, Some(callee), &libraries.markdown) {
            return Some("MarkdownIt");
        }
        let kind = libraries.templates.get(callee.name()?.as_ref()).copied();
        return kind.filter(|_| owned_by(scopes, Some(callee), &libraries.templates.keys().cloned().collect()));
    }
    if !callee.is("MemberExpression") {
        return None;
    }
    let method = member_name(callee)?;
    let owner = callee.node("object");
    match method.as_str() {
        "compile" if namespaced(scopes, owner, &libraries.handlebars) => Some("Handlebars.compile"),
        "compile" if namespaced(scopes, owner, &libraries.ejs) => Some("ejs.compile"),
        "template" if namespaced(scopes, owner, &libraries.lodash) => Some("_.template"),
        _ => None,
    }
}

fn is_schema(scopes: &Scopes, zod: &HashSet<String>, node: Node) -> bool {
    node.node("callee").is_some_and(|callee| {
        callee.is("MemberExpression")
            && owned_by(scopes, callee.node("object"), zod)
            && member_name(callee).is_some_and(|name| SCHEMAS.contains(&name.as_str()))
    })
}

fn method_call(node: Node) -> Option<(String, Node)> {
    let member = node
        .parent()
        .filter(|member| member.is("MemberExpression") && member.node("object") == Some(node))?;
    let call = member
        .parent()
        .filter(|call| call.is("CallExpression") && call.node("callee") == Some(member))?;
    Some((member_name(member)?, call))
}

fn chain_top(node: Node) -> Node {
    match method_call(node) {
        Some((name, call)) if !PARSES.contains(&name.as_str()) => chain_top(call),
        _ => node,
    }
}

fn every_use<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>, allowed: impl Fn(Node<'v>) -> bool) -> bool {
    let Some(parent) = node.parent().filter(|parent| parent.is("VariableDeclarator")) else {
        return false;
    };
    let is_const = parent
        .parent()
        .and_then(|declaration| declaration.text("kind"))
        .as_deref()
        == Some("const");
    let Some(id) = parent.node("id").filter(|id| is_const && id.is("Identifier")) else {
        return false;
    };
    let Some(symbol) = scopes.declared_named(id) else {
        return false;
    };
    let uses: Vec<Node> = scopes
        .references(symbol)
        .into_iter()
        .map(|reference| reference.identifier)
        .filter(|identifier| *identifier != id && !identifier.parent().is_some_and(|parent| parent.is("TSTypeQuery")))
        .collect();
    !uses.is_empty() && uses.into_iter().all(allowed)
}

fn parsed_at_once<'v>(scopes: &Scopes<'_, 'v>, top: Node<'v>) -> bool {
    let parses = |node| method_call(node).is_some_and(|(name, _)| PARSES.contains(&name.as_str()));
    parses(top) || every_use(scopes, top, parses)
}

fn fixed_setup(scopes: &Scopes, node: Node) -> bool {
    let Some((name, call)) = method_call(node) else {
        return false;
    };
    RENDERS.contains(&name.as_str()) || SETUPS.contains(&name.as_str()) && constant_arguments(scopes, call)
}

fn rendered_at_once(scopes: &Scopes, node: Node) -> bool {
    match method_call(node) {
        Some((name, call)) if SETUPS.contains(&name.as_str()) => {
            constant_arguments(scopes, call) && rendered_at_once(scopes, call)
        }
        Some((name, _)) if RENDERS.contains(&name.as_str()) => true,
        _ => every_use(scopes, node, |reference| fixed_setup(scopes, reference)),
    }
}

fn per_call<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> bool {
    let hosted = node
        .ancestors()
        .filter(|ancestor| is_function(*ancestor))
        .any(|function| {
            function.parent().is_some_and(|parent| parent.is("CallExpression")) && runs_once(function)
                || runs_on_mount_only(function)
        });
    enclosing_function(node).is_some_and(|function| {
        !hosted && !runs_once(function) && !in_catch(node, function) && !is_startup_function(env, function)
    })
}

fn runs_on_mount_only(function: Node) -> bool {
    let Some(call) = function.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let effect = call.node("callee").is_some_and(|callee| {
        callee.is("Identifier")
            && callee
                .name()
                .is_some_and(|name| name == "useEffect" || name == "useLayoutEffect")
    });
    let arguments = call.list("arguments");
    effect
        && arguments.first().copied().flatten() == Some(function)
        && arguments
            .get(1)
            .copied()
            .flatten()
            .is_some_and(|dependencies| dependencies.is("ArrayExpression") && dependencies.list("elements").is_empty())
}

pub fn built_per_call<'v>(env: Env<'_, '_, 'v>, libraries: &Libraries, node: Node<'v>) -> Option<&'static str> {
    let scopes = env.scopes;
    if node.is("CallExpression") && is_schema(scopes, &libraries.zod, node) {
        let top = chain_top(node);
        let fixed = parsed_at_once(scopes, top) && per_call(env, node) && is_fixed_schema(scopes, top, &libraries.zod);
        return fixed.then_some("z.object");
    }
    let kind = template_type(scopes, libraries, node)?;
    if !constant_arguments(scopes, node) || !per_call(env, node) {
        return None;
    }
    let used = if kind == "MarkdownIt" {
        rendered_at_once(scopes, node)
    } else {
        is_called(node) || every_use(scopes, node, is_called)
    };
    used.then_some(kind)
}
