//! Text that does not come with a request: the environment and URL search parameters. Only a boolean cast is reported
//! there, since it is the one misreading that stays silent.
use super::bindings::{import_of, is_from_package, resolved_expression};
use super::calls::parse_operands;
use super::fields::shapes::{is_property_assignment, object_entries, shorthand_name};
use super::fields::{leaf_problem, schema_problems, Finding};
use super::tree::{is_pa, key_name, member_text, string_like, Tree, T};
use super::Located;
use crate::typescript::rules::support::view::Node;

const MAX_SOURCE_DEPTH: usize = 6;
const ENVIRONMENT: &str = "environment";
const SEARCH_PARAMS: &str = "URL search parameters";
const PROCESS_MODULES: [&str; 2] = ["process", "node:process"];
const ENV_FACTORIES: [&str; 3] = ["@t3-oss/env-core", "@t3-oss/env-nextjs", "@t3-oss/env-nuxt"];
const ENV_SECTIONS: [&str; 3] = ["server", "client", "shared"];

struct Text {
    source: &'static str,
    name: Option<String>,
}

fn text(source: &'static str) -> Option<Text> {
    Some(Text { source, name: None })
}

fn accessed_name<'v>(tree: &Tree<'v>, member: Node<'v>) -> Option<String> {
    if is_pa(member) { member_text(member) } else { string_like(tree.field(member, "property")) }
}

fn is_process_env<'v>(tree: &Tree<'v>, member: Node<'v>) -> bool {
    if accessed_name(tree, member).as_deref() != Some("env") {
        return false;
    }
    let Some(owner) = tree.field(member, "object").and_then(T::bare) else { return false };
    owner.is("MetaProperty") || (owner.is("Identifier") && owner.name().is_some_and(|name| name == "process" || name == "Bun"))
}

fn identifier_text<'v>(tree: &Tree<'v>, node: Node<'v>, depth: usize) -> Option<Text> {
    if node.name().is_some_and(|name| name == "searchParams") {
        return text(SEARCH_PARAMS);
    }
    if let Some(binding) = import_of(tree, node) {
        let from_process = binding.source.is_some_and(|source| PROCESS_MODULES.contains(&source.as_str()));
        return (from_process && binding.imported.as_deref() == Some("env")).then_some(Text { source: ENVIRONMENT, name: None });
    }
    let resolved = resolved_expression(tree, Some(T { node, level: 0 }))?;
    text_of(tree, Some(resolved), depth + 1)
}

fn member_source<'v>(tree: &Tree<'v>, member: Node<'v>, depth: usize) -> Option<Text> {
    if is_process_env(tree, member) {
        return text(ENVIRONMENT);
    }
    let name = accessed_name(tree, member);
    if name.as_deref() == Some("searchParams") {
        return text(SEARCH_PARAMS);
    }
    let owner = text_of(tree, tree.field(member, "object"), depth + 1).filter(|owner| owner.source == ENVIRONMENT)?;
    Some(Text { source: owner.source, name })
}

fn call_source<'v>(tree: &Tree<'v>, call: Node<'v>, depth: usize) -> Option<Text> {
    let callee = tree.field(call, "callee")?.bare().filter(|callee| is_pa(*callee))?;
    let method = member_text(callee)?;
    let owner = tree.field(callee, "object")?;
    let first = tree.fields(call, "arguments").first().copied().flatten();
    if method == "fromEntries" && owner.bare().is_some_and(|owner| owner.name().is_some_and(|name| name == "Object")) {
        return text_of(tree, first, depth + 1);
    }
    let params = text_of(tree, Some(owner), depth + 1).filter(|params| params.source == SEARCH_PARAMS)?;
    match method.as_str() {
        "get" => Some(Text { source: params.source, name: string_like(first) }),
        "entries" => Some(params),
        _ => None,
    }
}

fn is_search_params_constructor<'v>(tree: &Tree<'v>, node: Node<'v>) -> bool {
    node.is("NewExpression") && tree.field(node, "callee").and_then(T::bare).is_some_and(|callee| callee.name().is_some_and(|name| name == "URLSearchParams"))
}

fn literal_source<'v>(tree: &Tree<'v>, literal: Node<'v>, depth: usize) -> Option<Text> {
    let mut first = None;
    for entry in object_entries(literal)? {
        let value = if entry.is("SpreadElement") {
            tree.field(entry, "argument")
        } else if is_property_assignment(entry) {
            tree.field(entry, "value")
        } else if entry.flag("shorthand") {
            shorthand_name(entry).map(|node| T { node, level: 0 })
        } else {
            None
        };
        let found = text_of(tree, value, depth + 1)?;
        first.get_or_insert(found.source);
    }
    text(first?)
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
        "TSAsExpression" | "TSSatisfiesExpression" | "TSNonNullExpression" => text_of(tree, tree.field(node, "expression"), depth + 1),
        "LogicalExpression" if node.text("operator").is_some_and(|operator| operator != "&&") => text_of(tree, tree.field(node, "left"), depth + 1),
        _ if is_search_params_constructor(tree, node) => text(SEARCH_PARAMS),
        _ => None,
    }
}

fn casts<'v>(findings: Vec<Finding<'v>>, source: &str) -> Vec<Located<'v>> {
    findings.into_iter().filter(|finding| finding.problem.cast).map(|finding| Located { finding, source: source.to_string() }).collect()
}

fn leaf<'v>(tree: &Tree<'v>, field: String, schema: T<'v>) -> Option<Finding<'v>> {
    leaf_problem(tree, Some(schema)).map(|problem| Finding { field, node: schema, problem })
}

fn factory_problems<'v>(tree: &Tree<'v>, call: Node<'v>) -> Vec<Located<'v>> {
    let callee = tree.field(call, "callee").and_then(T::bare).filter(|callee| callee.is("Identifier"));
    if !is_from_package(tree, callee, &ENV_FACTORIES) {
        return Vec::new();
    }
    let options = tree.fields(call, "arguments").first().copied().flatten().and_then(T::bare).and_then(object_entries);
    let sections = options.unwrap_or_default().into_iter().filter(|section| is_property_assignment(*section) && key_name(tree, *section).is_some_and(|name| ENV_SECTIONS.contains(&name.as_str())));
    let fields = sections.filter_map(|section| tree.field(section, "value")?.bare().and_then(object_entries)).flatten();
    let findings = fields.filter(|field| is_property_assignment(*field)).filter_map(|field| leaf(tree, key_name(tree, field)?, tree.field(field, "value")?)).collect();
    casts(findings, ENVIRONMENT)
}

pub fn cast_problems<'v>(tree: &Tree<'v>, call: Node<'v>) -> Vec<Located<'v>> {
    let Some((Some(schema), input)) = parse_operands(tree, call) else { return factory_problems(tree, call) };
    let Some(found) = text_of(tree, input, 0) else { return Vec::new() };
    let findings = schema_problems(tree, Some(schema)).unwrap_or_else(|| found.name.and_then(|name| leaf(tree, name, schema)).into_iter().collect());
    casts(findings, found.source)
}
