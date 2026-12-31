//! DifferentNameButSame: one class written in several ways in a file.
use super::super::fixes::{Fix, sentence};
use super::super::{Context, namefixes};
use super::chains::{BAD_NESTED, CHAINS, named_class, position};
use super::uses::{Uses, holder, is_qualifier};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, walk};
use tree_sitter::Node;

const DIFFERENT_NAME: &str = "This type is referred to in different ways within this file, which may be confusing.";

const OUTSIDE: &[&str] = &[
    "import_declaration",
    "module_import_declaration",
    "package_declaration",
    "switch_block_statement_group",
    "switch_rule",
];

/// What a name of the file says and the class it stands for, where the check looks at it.
fn read(context: &Context, part: Node) -> Option<(String, String)> {
    let holder = holder(part, OUTSIDE)?;
    let inner_creation = holder.kind() == "object_creation_expression"
        && holder.child_by_field_name("type") == Some(part)
        && children(holder).first().is_some_and(|first| first.kind() != "new");
    if inner_creation || CHAINS.contains(&part.tag()) && is_qualifier(context, holder) {
        return None;
    }
    named_class(context, part)
}

pub fn different_name_but_same(context: &Context, node: Node) {
    if node.tag() != "program" {
        return;
    }
    let mut classes = Uses::default();
    walk(node, |part| {
        if let Some((written, class)) = read(context, part) {
            classes.add(class, written, part);
        }
    });
    let own: Vec<String> = children(node)
        .into_iter()
        .filter_map(|declaration| context.resolver.scope.names.get(&declaration.id()).cloned())
        .collect();
    let is_own = |class: &str| {
        own.iter()
            .any(|top| class == top || class.starts_with(&format!("{top}.")))
    };
    for class in &classes.order {
        let row = &classes.rows[class];
        let has_lowercase = |(name, _): &(String, _)| name.starts_with(|first: char| first.is_ascii_lowercase());
        if row.len() >= 2 && !is_own(class) && !row.iter().any(has_lowercase) && !is_generic(context, class) {
            report_row(context, row);
        }
    }
}

/// Whether a class or one around it has type parameters.
fn is_generic(context: &Context, class: &str) -> bool {
    let ends = class.match_indices('.').map(|(at, _)| at).chain([class.len()]);
    ends.into_iter().any(|end| {
        let info = context.resolver.index.get(&class[..end]);
        info.is_some_and(|info| !info.type_parameters.is_empty())
    })
}

/// Reports the other spellings of a class by the shortest one that every place can use.
fn report_row(context: &Context, row: &[(String, Vec<Node>)]) {
    let mut names: Vec<&str> = row.iter().map(|(name, _)| name.as_str()).collect();
    names.sort_by(|a, b| a.len().cmp(&b.len()).then(a.cmp(b)));
    for name in names {
        let sites: Vec<Node> = row
            .iter()
            .filter(|(other, _)| other != name)
            .flat_map(|(_, sites)| sites.iter().copied())
            .collect();
        if BAD_NESTED.contains(&name) || !means_one_class(context, name, &sites) {
            continue;
        }
        let fix = sites.iter().fold(Fix::new(), |fix, site| {
            namefixes::rename_site(context, fix, *site, name)
        });
        let sentence = sentence(&context.file.text, std::slice::from_ref(&fix));
        let message = format!("{DIFFERENT_NAME}{sentence}");
        for at in sites {
            context.report_always("DifferentNameButSame", position(at), &message);
        }
        return;
    }
}

/// Whether the first part of a name stands for the same class at each of these places.
fn means_one_class(context: &Context, name: &str, sites: &[Node]) -> bool {
    let resolver = context.resolver;
    let first = name.split('.').next().unwrap_or(name);
    let meaning = |site: &Node| {
        let is_hidden = resolver.is_variable(*site, first);
        resolver.class_name(*site, first).filter(|_| !is_hidden)
    };
    let mut meanings = sites.iter().map(meaning);
    let known = meanings.next().flatten();
    known.is_some() && meanings.all(|found| found == known)
}
