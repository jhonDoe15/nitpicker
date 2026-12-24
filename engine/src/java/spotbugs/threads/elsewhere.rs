use super::super::Context;
use crate::engine::runner::parse;
use crate::engine::source::walk;
use crate::java::Java;
use crate::java::types::expr::{Receiver, unwrap};
use crate::java::types::model::Type;
use crate::java::types::scope::{FileScope, Resolver};
use std::collections::HashSet;
use tree_sitter::Node;

pub fn touched(context: &Context, own: &str, fields: &[&str]) -> HashSet<String> {
    let project = context.project;
    let all = || fields.iter().map(|field| (*field).to_string()).collect();
    if fields.is_empty() {
        return HashSet::new();
    }
    if project.extended.contains(own) {
        return all();
    }
    let package = context.resolver.scope.package.as_str();
    let mut found = HashSet::new();
    for path in neighbours(context, package) {
        let written = std::fs::read(&path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        if written.is_ok_and(|text| !fields.iter().any(|field| text.contains(field))) {
            continue;
        }
        let Some(file) = parse(&path.into(), &Java) else { return all() };
        let scope = FileScope::of(&file);
        let resolver = Resolver::new(&project.index, &file, &scope);
        walk(file.tree.root_node(), |node| {
            let Some(field) = node.child_by_field_name("field").filter(|_| node.kind() == "field_access") else { return };
            let name = file.text_of(field);
            if fields.contains(&name) && may_hold(&resolver, node, own) {
                found.insert(name.to_string());
            }
        });
    }
    found
}

fn may_hold(resolver: &Resolver, access: Node, own: &str) -> bool {
    let Some(object) = access.child_by_field_name("object").map(unwrap) else { return true };
    match resolver.receiver(object) {
        Some(Receiver::Value(Type::Class(kind, _))) => kind == own || resolver.index.get(&kind).is_none(),
        Some(Receiver::Value(Type::Primitive(_) | Type::Array(_)) | Receiver::Static(_)) => false,
        _ => true,
    }
}

fn neighbours(context: &Context, package: &str) -> Vec<String> {
    let index = &context.project.sources;
    let beside = |class: &str| class.rsplit_once('.').map_or(class.is_empty(), |(found, _)| found == package || found.starts_with(&format!("{package}.")));
    let mut paths: Vec<String> = index.iter().filter(|(class, path)| beside(class) && **path != context.file.path).map(|(_, path)| path.clone()).collect();
    paths.sort_unstable();
    paths.dedup();
    paths
}
