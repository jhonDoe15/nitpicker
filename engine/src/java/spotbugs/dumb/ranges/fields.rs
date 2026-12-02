//! Which fields of a class something other than the written stores may set before a read.
use super::super::super::Context;
use crate::engine::source::{children, named_children, walk};
use crate::java::Java;
use crate::java::types::expr::unwrap;
use crate::java::types::scope::{FileScope, Resolver};
use std::collections::HashSet;
use tree_sitter::Node;

/// Whether a source file other than this one stores into the field. SpotBugs reads the stores of every class of the
/// run, so a field of wider access than `private` is only followed here when no other file can change it. The
/// files are parsed again the first time a field asks; a store into a class the file cannot tell counts for any
/// class's field of that name.
pub fn stored_elsewhere(context: &Context, key: &(String, String)) -> bool {
    let project = context.project;
    let elsewhere = context.elsewhere;
    let writers = project.writers.get_or_init(|| {
        let mut paths: Vec<&String> = project.sources.values().collect();
        paths.sort();
        paths.dedup();
        let mut found: std::collections::HashMap<(String, String), HashSet<String>> = std::collections::HashMap::new();
        for file in paths.iter().filter_map(|path| crate::engine::runner::parse(&(*path).into(), &Java)) {
            let scope = FileScope::of(&file);
            let resolver = Resolver::new(&project.index, &file, &scope);
            let (other, _) = Context::of(&resolver, project, elsewhere, Some(Vec::new()));
            walk(file.tree.root_node(), |node| {
                let target = match node.kind() {
                    "assignment_expression" => node.child_by_field_name("left"),
                    "update_expression" => named_children(node).into_iter().find(|part| matches!(part.kind(), "identifier" | "field_access")),
                    _ => None,
                };
                let Some(target) = target.map(unwrap) else { return };
                let key = match super::super::super::fields::field_key(&other, target) {
                    Some(key) => key,
                    None if target.kind() == "field_access" => match target.child_by_field_name("field") {
                        Some(field) => ("?".to_string(), other.text(field).to_string()),
                        None => return,
                    },
                    None => return,
                };
                found.entry(key).or_default().insert(file.path.clone());
            });
        }
        found
    });
    let other = |files: Option<&HashSet<String>>| files.is_some_and(|files| files.iter().any(|path| *path != context.file.path));
    other(writers.get(key)) || other(writers.get(&("?".to_string(), key.1.clone())))
}

const LOMBOK_WRITERS: &[&str] = &["Setter", "Data", "Builder", "SuperBuilder", "AllArgsConstructor", "With", "Wither"];

/// Whether Lombok writes methods or constructors that store parameters into a field that is not `final`.
pub fn lombok_sets(context: &Context, class: Node, member: Node) -> bool {
    [class, member].into_iter().any(|holder| {
        let modifiers = children(holder).into_iter().find(|part| part.kind() == "modifiers");
        modifiers.is_some_and(|modifiers| {
            named_children(modifiers).into_iter().any(|annotation| {
                let name = annotation.child_by_field_name("name").map(|name| context.text(name)).unwrap_or_default();
                matches!(annotation.kind(), "marker_annotation" | "annotation") && LOMBOK_WRITERS.contains(&name.rsplit('.').next().unwrap_or(name))
            })
        })
    })
}

/// Whether every constructor (or a static initializer, for a static field) sets a field in a statement of its own
/// body, so that its default value never reaches a reader.
pub fn always_set(context: &Context, body: Node, name: &str, statics: bool) -> bool {
    let sets = |block: Node| {
        named_children(block).into_iter().any(|statement| {
            let assignment = statement.named_child(0).filter(|inner| statement.kind() == "expression_statement" && inner.kind() == "assignment_expression");
            assignment.and_then(|inner| inner.child_by_field_name("left")).is_some_and(|left| {
                let left = unwrap(left);
                let named = if left.kind() == "field_access" { left.child_by_field_name("field") } else { Some(left) };
                named.is_some_and(|named| named.kind() == "identifier" && context.text(named) == name)
            })
        })
    };
    let members = children(body);
    if statics {
        return members.iter().any(|member| member.kind() == "static_initializer" && member.named_child(0).is_some_and(sets));
    }
    let constructors: Vec<Node> = members.into_iter().filter(|member| member.kind() == "constructor_declaration").collect();
    !constructors.is_empty()
        && constructors.into_iter().all(|constructor| {
            let Some(block) = constructor.child_by_field_name("body") else { return false };
            let first = named_children(block).into_iter().next();
            let this = |first: Node| first.child_by_field_name("constructor").is_some_and(|call| call.kind() == "this");
            let delegates = first.is_some_and(|first| first.kind() == "explicit_constructor_invocation" && this(first));
            delegates || sets(block)
        })
}

