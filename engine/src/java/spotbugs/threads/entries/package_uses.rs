use super::super::super::Context;
use crate::engine::runner::parse_in;
use crate::engine::source::{SourceFile, children, read_text_in, walk};
use crate::java::Java;
use crate::java::types::expr::{Receiver, unwrap};
use crate::java::types::model::Type;
use crate::java::types::scope::{FileScope, Resolver};
use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use tree_sitter::Node;

pub fn touched(context: &Context, own: &str, top: Node, fields: &[&str]) -> HashSet<String> {
    let project = context.project;
    let all = || fields.iter().map(|field| (*field).to_string()).collect();
    if fields.is_empty() {
        return HashSet::new();
    }
    if project.extended.contains(own) {
        return all();
    }
    let mut found = HashSet::new();
    for beside in children(context.file.tree.root_node())
        .into_iter()
        .filter(|part| part.id() != top.id())
    {
        collect(context.file, context.resolver, (beside, own), fields, &mut found);
    }
    for path in neighbours(context) {
        let path = PathBuf::from(path);
        let Some(text) = read_text_in(&path, project.encoding) else {
            return all();
        };
        if !names_any(&text, fields) {
            continue;
        }
        let Some(file) = parse_in(&path, &Java, project.encoding) else {
            return all();
        };
        let scope = FileScope::of(&file);
        let resolver = Resolver::new(&project.index, &file, &scope);
        collect(&file, &resolver, (file.tree.root_node(), own), fields, &mut found);
    }
    found
}

fn names_any(text: &str, fields: &[&str]) -> bool {
    let letter =
        |found: Option<char>| found.is_some_and(|letter| letter.is_alphanumeric() || letter == '_' || letter == '$');
    text.contains("\\u")
        || fields.iter().any(|field| {
            text.match_indices(field).any(|(at, _)| {
                !letter(text[..at].chars().next_back()) && !letter(text[at + field.len()..].chars().next())
            })
        })
}

fn collect(
    file: &SourceFile,
    resolver: &Resolver,
    (within, own): (Node, &str),
    fields: &[&str],
    found: &mut HashSet<String>,
) {
    walk(within, |node| {
        let Some(field) = node
            .child_by_field_name("field")
            .filter(|_| node.kind() == "field_access")
        else {
            return;
        };
        let name = file.text_of(field);
        if fields.contains(&name) && may_hold(resolver, node, own) {
            found.insert(name.to_string());
        }
    });
}

fn may_hold(resolver: &Resolver, access: Node, own: &str) -> bool {
    let Some(object) = access.child_by_field_name("object").map(unwrap) else {
        return true;
    };
    match resolver.receiver(object) {
        Some(Receiver::Value(Type::Class(kind, _))) => kind == own || resolver.index.get(&kind).is_none(),
        Some(Receiver::Value(Type::Primitive(_) | Type::Array(_)) | Receiver::Static(_)) => false,
        _ => true,
    }
}

fn neighbours<'a>(context: &'a Context) -> BTreeSet<&'a str> {
    let package = context.resolver.scope.package.as_str();
    let sources = context.project.sources.iter();
    let beside = sources.filter(|(class, _)| class.rsplit_once('.').map_or("", |(found, _)| found) == package);
    beside
        .map(|(_, path)| path.as_str())
        .filter(|path| *path != context.file.path)
        .collect()
}
