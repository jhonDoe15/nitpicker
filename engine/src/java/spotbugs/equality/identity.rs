//! When an inherited `equals(Object)` is identity by design, so fields a subclass adds stay out of it on purpose
//! (#4044): `equality::equals` asks this before it reports EQ_DOESNT_OVERRIDE_EQUALS outside `--spotbugs-exact`.
//! Two shapes count. A persistent class (`@Entity`, `@MappedSuperclass`, `@Embeddable`) whose `equals` comes from
//! a mapped part of its own hierarchy: entity identity is the primary key, and mutable state in `equals` breaks
//! sets of entities. And an `equals` that tests `getClass()` against the argument's and compares only some of its
//! class's own fields: it is defined by a key, and a subclass's new fields are not part of it.
use super::super::Context;
use super::equals::takes;
use crate::engine::source::{named_children, walk};
use crate::java::Java;
use crate::java::types::expr::unwrap;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, OBJECT, flag};
use crate::java::types::scope::{FileScope, Resolver};
use std::collections::HashSet;
use tree_sitter::Node;

const PERSISTENCE: [&str; 2] = ["javax.persistence.", "jakarta.persistence."];
const PERSISTENT: &[&str] = &["Entity", "MappedSuperclass", "Embeddable"];
const MAPPED: &[&str] = &["Entity", "MappedSuperclass"];

fn marked(info: &ClassInfo, kinds: &[&str]) -> bool {
    let kind = |name: &String| PERSISTENCE.iter().filter_map(|prefix| name.strip_prefix(prefix)).any(|rest| kinds.contains(&rest));
    info.class_annotations.iter().any(kind)
}

/// Whether the class is persistent and a mapped class between it and `declaring` (that one included) passes the
/// `equals` down: a class that only borrows an entity base's API, unmarked, keeps being reported.
pub fn persistent(index: &TypeIndex, own: &str, declaring: &str) -> bool {
    let Some(start) = index.get(own).filter(|start| marked(start, PERSISTENT)) else { return false };
    let mut next = start.superclass.clone();
    while let Some(info) = next.as_deref().and_then(|name| index.get(name)) {
        if marked(info, MAPPED) {
            return true;
        }
        if info.name == declaring {
            return false;
        }
        next = info.superclass.clone();
    }
    false
}

/// Whether the source of `info` declares an `equals(Object)` defined by a key. A class read only from a class file
/// shows no body, so it never counts.
pub fn keyed(context: &Context, info: &ClassInfo) -> bool {
    if let Some(class) = context.classes.get(&info.name) {
        return keyed_in(context, *class, info);
    }
    let Some(path) = context.project.sources.get(&info.name) else { return false };
    let Some(file) = crate::engine::runner::parse(&path.into(), &Java) else { return false };
    let scope = FileScope::of(&file);
    let resolver = Resolver::new(&context.project.index, &file, &scope);
    let (other, _) = Context::of(&resolver, context.project, context.elsewhere, Some(Vec::new()));
    other.classes.get(&info.name).is_some_and(|class| keyed_in(&other, *class, info))
}

fn keyed_in(context: &Context, class: Node, info: &ClassInfo) -> bool {
    let members = class.child_by_field_name("body").map(named_children).unwrap_or_default();
    let equals = members.into_iter().find(|member| {
        let parameters = member.child_by_field_name("parameters");
        let named = member.child_by_field_name("name").is_some_and(|name| context.text(name) == "equals");
        member.kind() == "method_declaration" && named && takes(&context.resolver.parameters(parameters).0, OBJECT)
    });
    let Some(body) = equals.and_then(|equals| equals.child_by_field_name("body")) else { return false };
    let own: HashSet<&str> = info.fields.iter().filter(|field| field.flags & flag::STATIC == 0).map(|field| field.name.as_str()).collect();
    let mut compared = HashSet::new();
    let mut exact = false;
    walk(body, |node| {
        exact |= compares_classes(context, node);
        if matches!(node.kind(), "identifier" | "field_access") {
            let key = super::super::fields::field_key(context, node).filter(|(holder, name)| *holder == info.name && own.contains(name.as_str()));
            compared.extend(key.map(|(_, name)| name));
        }
    });
    exact && !compared.is_empty() && compared.len() < own.len()
}

fn class_call(context: &Context, node: Option<Node>) -> bool {
    let Some(node) = node.map(unwrap).filter(|node| node.kind() == "method_invocation") else { return false };
    let named = node.child_by_field_name("name").is_some_and(|name| context.text(name) == "getClass");
    named && node.child_by_field_name("arguments").is_some_and(|list| list.named_child_count() == 0)
}

/// `getClass() != o.getClass()`, `==` or `getClass().equals(o.getClass())`: only objects of one class are equal.
fn compares_classes(context: &Context, node: Node) -> bool {
    match node.kind() {
        "binary_expression" => {
            let operator = node.child_by_field_name("operator").map(|operator| operator.kind());
            matches!(operator, Some("==" | "!="))
                && class_call(context, node.child_by_field_name("left"))
                && class_call(context, node.child_by_field_name("right"))
        }
        "method_invocation" => {
            let named = node.child_by_field_name("name").is_some_and(|name| context.text(name) == "equals");
            let argument = node.child_by_field_name("arguments").and_then(|list| list.named_child(0));
            named && class_call(context, node.child_by_field_name("object")) && class_call(context, argument)
        }
        _ => false,
    }
}
