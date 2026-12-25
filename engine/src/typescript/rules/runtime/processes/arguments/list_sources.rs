//! `list-sources.mts`: whether a value is a file listing or a glob result, and the lists joined into one string.
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::resolve::wrapped_expression;
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

const LISTINGS: [&str; 9] = [
    "readdirSync",
    "readdir",
    "globSync",
    "glob",
    "globby",
    "globbySync",
    "fastGlob",
    "fg",
    "walkSync",
];
const GLOB_OWNERS: [&str; 5] = ["glob", "fg", "fastGlob", "fastglob", "globby"];
const FS_OWNERS: [&str; 6] = ["fs", "fsp", "fsPromises", "promises", "fse", "fsExtra"];
const DIRECTORY_READS: [&str; 2] = ["readdir", "readdirSync"];
const PASS_STEPS: [&str; 8] = [
    "filter", "map", "flatMap", "flat", "sort", "toSorted", "reverse", "concat",
];
const MAX_SOURCES: usize = 32;
const WRAPPER_KINDS: [&str; 4] = [
    "AwaitExpression",
    "TSAsExpression",
    "TSNonNullExpression",
    "ChainExpression",
];
const PATH_MODULES: [&str; 2] = ["path", "node:path"];

/// `resolvedValue`: the value a node comes to by following constants and the wrappers around values.
pub fn resolved_value<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>) -> Option<Node<'v>> {
    let mut seen = HashSet::new();
    let mut current = node?;
    loop {
        seen.insert(current.index);
        let resolved = env.resolve_constant(Some(current));
        let next = if resolved == Some(current) {
            wrapped_expression(current, &WRAPPER_KINDS)
        } else {
            resolved
        };
        match next.filter(|next| !seen.contains(&next.index)) {
            Some(next) => current = next,
            None => return Some(current),
        }
    }
}

fn is_listing_call(callee: Node) -> bool {
    if callee.is("MemberExpression") {
        let name = name_of(callee.node("property")).unwrap_or_default();
        let owner = name_of(callee.node("object")).unwrap_or_default();
        if DIRECTORY_READS.contains(&name.as_str()) {
            return FS_OWNERS.contains(&owner.as_str());
        }
        return GLOB_OWNERS.contains(&owner.as_str()) && (LISTINGS.contains(&name.as_str()) || name == "sync");
    }
    LISTINGS.contains(&name_of(Some(callee)).unwrap_or_default().as_str())
}

fn listing_sources<'v>(value: Node<'v>) -> Vec<Option<Node<'v>>> {
    if value.is("ArrayExpression") {
        return value
            .list("elements")
            .into_iter()
            .flatten()
            .filter(|element| element.is("SpreadElement"))
            .map(|element| element.node("argument"))
            .collect();
    }
    let Some(callee) = value
        .node("callee")
        .filter(|callee| value.is("CallExpression") && callee.is("MemberExpression"))
    else {
        return Vec::new();
    };
    let property = name_of(callee.node("property")).unwrap_or_default();
    if name_of(callee.node("object")).as_deref() == Some("Array") && property == "from" {
        return vec![value.list("arguments").first().copied().flatten()];
    }
    if PASS_STEPS.contains(&property.as_str()) {
        vec![callee.node("object")]
    } else {
        Vec::new()
    }
}

/// `isListing`: whether a value is, or is made from, a directory read or a glob.
pub fn is_listing<'v>(env: Env<'_, '_, 'v>, start: Option<Node<'v>>) -> bool {
    let mut pending = vec![start];
    let mut index = 0;
    while index < pending.len() {
        let node = pending[index];
        index += 1;
        let Some(value) = resolved_value(env, node).filter(|_| pending.len() <= MAX_SOURCES) else {
            continue;
        };
        if value.is("CallExpression") && value.node("callee").is_some_and(is_listing_call) {
            return true;
        }
        pending.extend(listing_sources(value));
    }
    false
}

/// `joinedList`: the list a `list.join(separator)` joins, and the separator.
pub fn joined_list<'v>(node: Node<'v>) -> Option<(Node<'v>, Option<Node<'v>>)> {
    let callee = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))?;
    if name_of(callee.node("property")).as_deref() != Some("join") {
        return None;
    }
    Some((
        callee.node("object")?,
        node.list("arguments").first().copied().flatten(),
    ))
}

/// `isPathDelimiter`: `path.delimiter`, or `delimiter` imported from `path`.
pub fn is_path_delimiter<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>) -> bool {
    let Some(node) = node else { return false };
    if node.is("MemberExpression") {
        let owner = name_of(node.node("object")).unwrap_or_default();
        return name_of(node.node("property")).as_deref() == Some("delimiter")
            && matches!(owner.as_str(), "path" | "posix" | "win32");
    }
    if !node.is("Identifier") {
        return false;
    }
    let Some(definition) = env.first_def(node) else {
        return false;
    };
    let source = definition
        .node
        .parent()
        .filter(|parent| parent.is("ImportDeclaration"))
        .and_then(|parent| parent.node("source"))
        .and_then(|source| source.text("value"));
    let imported = definition
        .node
        .node("imported")
        .filter(|_| definition.node.is("ImportSpecifier"));
    source.is_some_and(|source| PATH_MODULES.contains(&source.as_ref()))
        && name_of(imported).as_deref() == Some("delimiter")
}
