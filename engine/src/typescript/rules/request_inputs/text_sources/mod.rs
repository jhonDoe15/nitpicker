//! Text that does not come with a request: the environment and URL search parameters. Only a boolean cast is reported
//! there, since it is the one misreading that stays silent.
mod rebound;

use super::Located;
use super::bindings::{import_of, is_from_package, local_declaration, resolved_expression};
use super::calls::parse_operands;
use super::fields::shapes::{is_property_assignment, object_entries, shorthand_name};
use super::fields::{Finding, leaf_problem, schema_problems};
use super::tree::{T, Tree, is_pa, key_name, member_text, string_like};
use crate::typescript::rules::support::view::Node;

const MAX_SOURCE_DEPTH: usize = 6;
const ENVIRONMENT: &str = "environment";
const SEARCH_PARAMS: &str = "URL search parameters";
const PROCESS_MODULES: [&str; 2] = ["process", "node:process"];
const ENV_FACTORIES: [&str; 3] = ["@t3-oss/env-core", "@t3-oss/env-nextjs", "@t3-oss/env-nuxt"];
const ENV_SECTIONS: [&str; 3] = ["server", "client", "shared"];

const VITE_FLAGS: [&str; 3] = ["DEV", "PROD", "SSR"];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Environment,
    ViteEnvironment,
    Params,
    Query,
}

struct Text {
    kind: Kind,
    name: Option<String>,
    keys: Option<Vec<String>>,
}

fn text(kind: Kind) -> Option<Text> {
    Some(Text {
        kind,
        name: None,
        keys: None,
    })
}

fn accessed_name<'v>(tree: &Tree<'v>, member: Node<'v>) -> Option<String> {
    if is_pa(member) {
        member_text(member)
    } else {
        string_like(tree.field(member, "property"))
    }
}

fn is_global<'v>(tree: &Tree<'v>, node: Node<'v>) -> bool {
    if rebound::is_rebound(node) || local_declaration(tree, node).is_some() {
        return false;
    }
    import_of(tree, node).is_none_or(|binding| {
        binding
            .source
            .is_some_and(|source| PROCESS_MODULES.contains(&source.as_str()))
    })
}

fn environment_member<'v>(tree: &Tree<'v>, member: Node<'v>) -> Option<Kind> {
    if accessed_name(tree, member).as_deref() != Some("env") {
        return None;
    }
    let owner = tree.field(member, "object").and_then(T::bare)?;
    if owner.is("MetaProperty") {
        return Some(Kind::ViteEnvironment);
    }
    let global = owner.is("Identifier")
        && owner.name().is_some_and(|name| name == "process" || name == "Bun")
        && is_global(tree, owner);
    global.then_some(Kind::Environment)
}

fn identifier_text<'v>(tree: &Tree<'v>, node: Node<'v>, depth: usize) -> Option<Text> {
    if node.name().is_some_and(|name| name == "searchParams") {
        return text(Kind::Params);
    }
    if rebound::is_rebound(node) {
        return None;
    }
    if let Some(binding) = import_of(tree, node) {
        let from_process = binding
            .source
            .is_some_and(|source| PROCESS_MODULES.contains(&source.as_str()));
        return (from_process && binding.imported.as_deref() == Some("env"))
            .then(|| text(Kind::Environment))
            .flatten();
    }
    let resolved = resolved_expression(tree, Some(T { node, level: 0 }))?;
    text_of(tree, Some(resolved), depth + 1)
}

fn member_source<'v>(tree: &Tree<'v>, member: Node<'v>, depth: usize) -> Option<Text> {
    if let Some(kind) = environment_member(tree, member) {
        return text(kind);
    }
    let name = accessed_name(tree, member);
    if name.as_deref() == Some("searchParams") {
        return text(Kind::Params);
    }
    let owner = text_of(tree, tree.field(member, "object"), depth + 1)?;
    let variable =
        matches!(owner.kind, Kind::Environment | Kind::ViteEnvironment) && owner.name.is_none() && owner.keys.is_none();
    let built_in =
        owner.kind == Kind::ViteEnvironment && name.as_deref().is_some_and(|name| VITE_FLAGS.contains(&name));
    (variable && !built_in).then_some(Text {
        kind: owner.kind,
        name,
        keys: None,
    })
}

fn call_source<'v>(tree: &Tree<'v>, call: Node<'v>, depth: usize) -> Option<Text> {
    let callee = tree.field(call, "callee")?.bare().filter(|callee| is_pa(*callee))?;
    let method = member_text(callee)?;
    let owner = tree.field(callee, "object")?;
    let first = tree.fields(call, "arguments").first().copied().flatten();
    if method == "fromEntries"
        && owner
            .bare()
            .is_some_and(|owner| owner.name().is_some_and(|name| name == "Object"))
    {
        return text_of(tree, first, depth + 1)
            .filter(|entries| entries.kind == Kind::Params)
            .and_then(|_| text(Kind::Query));
    }
    let params = text_of(tree, Some(owner), depth + 1).filter(|params| params.kind == Kind::Params)?;
    match method.as_str() {
        "get" => Some(Text {
            kind: Kind::Query,
            name: string_like(first),
            keys: None,
        }),
        "entries" => Some(params),
        _ => None,
    }
}

fn is_search_params_constructor<'v>(tree: &Tree<'v>, node: Node<'v>) -> bool {
    node.is("NewExpression")
        && tree
            .field(node, "callee")
            .and_then(T::bare)
            .is_some_and(|callee| callee.name().is_some_and(|name| name == "URLSearchParams"))
}

fn literal_source<'v>(tree: &Tree<'v>, literal: Node<'v>, depth: usize) -> Option<Text> {
    let mut first = None;
    let mut keys = Some(Vec::new());
    for entry in object_entries(literal)? {
        let (key, value) = if entry.is("SpreadElement") {
            (None, tree.field(entry, "argument"))
        } else if is_property_assignment(entry) {
            (Some(key_name(tree, entry)?), tree.field(entry, "value"))
        } else if entry.flag("shorthand") {
            let name = shorthand_name(entry)?;
            (Some(name.name()?.into_owned()), Some(T { node: name, level: 0 }))
        } else {
            return None;
        };
        let found = text_of(tree, value, depth + 1).filter(|found| found.kind != Kind::Params)?;
        first.get_or_insert(found.kind);
        match (key, keys.as_mut()) {
            (Some(key), Some(keys)) => keys.push(key),
            _ => keys = None,
        }
    }
    Some(Text {
        kind: first?,
        name: None,
        keys,
    })
}

fn text_of<'v>(tree: &Tree<'v>, expression: Option<T<'v>>, depth: usize) -> Option<Text> {
    if depth > MAX_SOURCE_DEPTH {
        return None;
    }
    let node = expression?.node;
    match node.kind() {
        "Identifier" => identifier_text(tree, node, depth),
        "MemberExpression" => member_source(tree, node, depth),
        "CallExpression" => call_source(tree, node, depth),
        "ObjectExpression" => literal_source(tree, node, depth),
        "TSAsExpression" | "TSSatisfiesExpression" | "TSNonNullExpression" => {
            text_of(tree, tree.field(node, "expression"), depth + 1)
        }
        "LogicalExpression" if node.text("operator").is_some_and(|operator| operator != "&&") => {
            text_of(tree, tree.field(node, "left"), depth + 1)
        }
        _ if is_search_params_constructor(tree, node) => text(Kind::Params),
        _ => None,
    }
}

fn supplied(found: &Text, field: &str) -> bool {
    let key = field.split('.').next().unwrap_or(field);
    let built_in = found.kind == Kind::ViteEnvironment && VITE_FLAGS.contains(&key);
    !built_in
        && found
            .keys
            .as_ref()
            .is_none_or(|keys| keys.iter().any(|name| name == key))
}

fn casts<'v>(call: Node<'v>, findings: Vec<Finding<'v>>, source: &str) -> Vec<Located<'v>> {
    findings
        .into_iter()
        .filter(|finding| finding.problem.cast)
        .map(|finding| Located {
            finding,
            source: source.to_string(),
            binding: T { node: call, level: 0 },
        })
        .collect()
}

fn leaf<'v>(tree: &Tree<'v>, field: String, schema: T<'v>) -> Option<Finding<'v>> {
    leaf_problem(tree, Some(schema)).map(|problem| Finding {
        field,
        node: schema,
        problem,
    })
}

fn factory_problems<'v>(tree: &Tree<'v>, call: Node<'v>) -> Vec<Located<'v>> {
    let callee = tree
        .field(call, "callee")
        .and_then(T::bare)
        .filter(|callee| callee.is("Identifier"));
    if !is_from_package(tree, callee, &ENV_FACTORIES) {
        return Vec::new();
    }
    let options = tree
        .fields(call, "arguments")
        .first()
        .copied()
        .flatten()
        .and_then(T::bare)
        .and_then(object_entries);
    let sections = options.unwrap_or_default().into_iter().filter(|section| {
        is_property_assignment(*section)
            && key_name(tree, *section).is_some_and(|name| ENV_SECTIONS.contains(&name.as_str()))
    });
    let fields = sections
        .filter_map(|section| tree.field(section, "value")?.bare().and_then(object_entries))
        .flatten();
    let findings = fields
        .filter(|field| is_property_assignment(*field))
        .filter_map(|field| leaf(tree, key_name(tree, field)?, tree.field(field, "value")?))
        .collect();
    casts(call, findings, ENVIRONMENT)
}

pub fn cast_problems<'v>(tree: &Tree<'v>, call: Node<'v>) -> Vec<Located<'v>> {
    let Some((Some(schema), input)) = parse_operands(tree, call) else {
        return factory_problems(tree, call);
    };
    let Some(found) = text_of(tree, input, 0) else {
        return Vec::new();
    };
    let source = match found.kind {
        Kind::Environment | Kind::ViteEnvironment => ENVIRONMENT,
        Kind::Query => SEARCH_PARAMS,
        Kind::Params => return Vec::new(),
    };
    let findings = match schema_problems(tree, Some(schema)) {
        Some(fields) => fields
            .into_iter()
            .filter(|finding| supplied(&found, &finding.field))
            .collect(),
        None => found
            .name
            .and_then(|name| leaf(tree, name, schema))
            .into_iter()
            .collect(),
    };
    casts(call, findings, source)
}
