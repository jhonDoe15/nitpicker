//! `no-generic-name`: files, folders and types named utils, helpers, common, misc or manager. A type whose name
//! ends in the same word as a type it extends or implements follows that library's naming and is left alone.
use super::generic_words::{is_generic_name, last_word};
use super::project_parts;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

const RULE: &str = "no-generic-name";
const ROUTE: &str = "Pure logic shared between features goes in the shared folder under a name that says what it does. An exception fits only for a name a tool or framework requires.";
const TYPES: [&str; 5] = [
    "ClassDeclaration",
    "ClassExpression",
    "TSInterfaceDeclaration",
    "TSTypeAliasDeclaration",
    "TSEnumDeclaration",
];
const ROLE_SUFFIXES: &[&str] = &[
    "d",
    "service",
    "services",
    "config",
    "controller",
    "module",
    "test",
    "spec",
    "type",
    "types",
    "dto",
    "entity",
    "model",
    "schema",
    "store",
    "resolver",
    "guard",
    "pipe",
    "middleware",
    "repository",
    "stories",
];

/// `path.parse(file).name`: the file name without its last extension.
fn parsed_name(base: &str) -> &str {
    match base.rfind('.') {
        Some(at) if at > 0 && base != ".." => &base[..at],
        _ => base,
    }
}

fn file_stem(file: &str) -> String {
    let segments: Vec<&str> = parsed_name(file).split('.').collect();
    let last = segments
        .iter()
        .enumerate()
        .rposition(|(index, segment)| index == 0 || !ROLE_SUFFIXES.contains(&segment.to_lowercase().as_str()))
        .unwrap_or(0);
    segments[..=last].join(".")
}

fn superclass_names(node: Node) -> Vec<String> {
    let mut heritage: Vec<Node> = node.node("superClass").into_iter().collect();
    heritage.extend(node.nodes("implements"));
    heritage.extend(node.nodes("extends"));
    heritage
        .into_iter()
        .map(|item| item.node("expression").unwrap_or(item))
        .map(|item| {
            if item.is("MemberExpression") {
                item.node("property").unwrap_or(item)
            } else {
                item
            }
        })
        .filter(|item| item.is("Identifier"))
        .filter_map(|item| item.name().map(Cow::into_owned))
        .collect()
}

fn type_kind(node: Node) -> bool {
    TYPES.contains(&node.kind())
        || (node.is("TSModuleDeclaration") && node.node("id").is_some_and(|id| id.is("Identifier")))
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let parts = project_parts(context.display());
    let stem = file_stem(parts.last().map_or("", String::as_str));
    if is_generic_name(&stem) {
        let message = format!(
            "File name \"{stem}\" says nothing about what the file holds. Name it for what it does (`price-rounding.ts`), not utils, helpers, common, misc or manager. {ROUTE}"
        );
        context.report_at(RULE, 0, message);
    }
    if let Some(folder) = parts[..parts.len().saturating_sub(1)]
        .iter()
        .find(|part| is_generic_name(part))
    {
        let message = format!(
            "Folder \"{folder}/\" says nothing about what its files hold. Name it for what they do, not utils, helpers, common, misc or manager. {ROUTE}"
        );
        context.report_at(RULE, 0, message);
    }
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| type_kind(*node)) {
        let Some(id) = node.node("id").filter(|id| id.is("Identifier")) else {
            continue;
        };
        let Some(name) = id.name() else { continue };
        let word = last_word(&name);
        if is_generic_name(&name)
            && !superclass_names(node)
                .iter()
                .any(|superclass| last_word(superclass) == word)
        {
            found.push((id.start(), id.end(), name.into_owned()));
        }
    }
    for (start, end, name) in found {
        let message = format!(
            "Type name \"{name}\" says nothing about what it does. Name it for its job (`PriceRounder`, `OrderTotals`), not Utils, Helper, Manager, Common or Misc. {ROUTE}"
        );
        context.report_range(RULE, start, Some(end), message);
    }
}
