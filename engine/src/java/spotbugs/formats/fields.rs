//! What reading a string field gives, as SpotBugs sums up the stores of every class of the run: the one value all
//! stores put there. An initializer counts as a store; an instance field without one also holds `null` when a
//! constructor that does not call `this(...)` (or the default one) and the instance initializers leave it unset. A
//! public or `volatile` field, a field of a class outside the run, a field Lombok may write and a field nothing is
//! stored in give nothing, and so does a store of another field's value. The files are parsed again the first time a
//! field read asks.
use super::super::Context;
use super::locals;
use crate::engine::source::{children, named_children, parent, walk};
use crate::java::Java;
use crate::java::helpers::has_modifier;
use crate::java::types::expr::unwrap;
use crate::java::types::model::flag;
use crate::java::types::scope::{FileScope, Resolver, enclosing_types};
use std::collections::HashMap;
use tree_sitter::Node;

/// A stored value: `Some` text, or `None` for `null` or a value SpotBugs does not know.
type Stores = HashMap<(String, String), Vec<Option<String>>>;

const WRITERS: &[&str] = &[
    "Setter",
    "Data",
    "Builder",
    "SuperBuilder",
    "AllArgsConstructor",
    "RequiredArgsConstructor",
    "With",
    "Wither",
    "Value",
];

thread_local! {
    /// Set while the stores are summed up: a field read stored into a field is then unknown.
    static GATHERING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn value(context: &Context, node: Node) -> Option<String> {
    if GATHERING.get() {
        return None;
    }
    let key = super::super::fields::field_key(context, node)?;
    let (info, field) = context.resolver.index.field(&key.0, &key.1)?;
    let fixed = field.flags & flag::PUBLIC != 0 || context.volatiles.contains(&key);
    if fixed || !context.resolver.index.from_source(&info.name) {
        return None;
    }
    let project = context.project;
    let elsewhere = context.elsewhere;
    let summaries = project.string_fields.get_or_init(|| {
        let mut paths: Vec<&String> = project.sources.values().collect();
        paths.sort();
        paths.dedup();
        let mut stores = Stores::new();
        GATHERING.set(true);
        for file in paths
            .iter()
            .filter_map(|path| crate::engine::runner::parse(&(*path).into(), &Java))
        {
            let scope = FileScope::of(&file);
            let resolver = Resolver::new(&project.index, &file, &scope);
            let (other, _) = Context::of(&resolver, project, elsewhere, Some(Vec::new()));
            gather(&other, &mut stores);
        }
        GATHERING.set(false);
        stores
            .into_iter()
            .map(|(key, values)| {
                (
                    key,
                    values
                        .first()
                        .cloned()
                        .flatten()
                        .filter(|first| values.iter().all(|one| one.as_ref() == Some(first))),
                )
            })
            .collect()
    });
    summaries.get(&key).cloned().flatten()
}

fn gather(context: &Context, stores: &mut Stores) {
    let mut flows = HashMap::new();
    walk(context.file.tree.root_node(), |node| match node.kind() {
        "field_declaration" => declared(context, node, &mut flows, stores),
        "assignment_expression" | "update_expression" => {
            let target = if node.kind() == "assignment_expression" {
                node.child_by_field_name("left")
            } else {
                node.named_child(0)
            };
            let Some(key) = target
                .map(unwrap)
                .and_then(|target| super::super::fields::field_key(context, target))
            else {
                return;
            };
            let plain = node
                .child_by_field_name("operator")
                .is_some_and(|operator| context.text(operator) == "=");
            let held = node
                .child_by_field_name("right")
                .filter(|_| plain)
                .and_then(|right| locals::value(context, &mut flows, right));
            stores.entry(key).or_default().push(held);
        }
        _ => {}
    });
}

fn declared(context: &Context, field: Node, flows: &mut HashMap<usize, locals::Values>, stores: &mut Stores) {
    let Some(body) = parent(field).filter(|body| body.kind() == "class_body") else {
        return;
    };
    let Some(class) = parent(body) else { return };
    let Some(own) = enclosing_types(context.resolver.scope, field).into_iter().next() else {
        return;
    };
    let lombok = [class, field].iter().any(|holder| {
        WRITERS
            .iter()
            .any(|name| super::super::lombok::annotated(context, *holder, name))
    });
    for declarator in children(field)
        .into_iter()
        .filter(|part| part.kind() == "variable_declarator")
    {
        let Some(name) = declarator.child_by_field_name("name") else {
            continue;
        };
        let name = context.text(name).to_string();
        let entry = stores.entry((own.clone(), name.clone())).or_default();
        if lombok {
            entry.push(None);
        }
        match declarator.child_by_field_name("value") {
            Some(value) => entry.push(locals::value(context, flows, value)),
            None if !has_modifier(field, "static") && !always_set(context, body, &name) => entry.push(None),
            None => {}
        }
    }
}

/// Whether every constructor that does not call `this(...)`, or an instance initializer, stores into the field.
fn always_set(context: &Context, body: Node, name: &str) -> bool {
    let sets = |code: Node| {
        let mut found = false;
        walk(code, |node| {
            let target = node
                .child_by_field_name("left")
                .filter(|_| node.kind() == "assignment_expression")
                .map(unwrap);
            let named = target.and_then(|target| {
                if target.kind() == "field_access" {
                    target.child_by_field_name("field")
                } else {
                    Some(target)
                }
            });
            found |= named.is_some_and(|named| named.kind() == "identifier" && context.text(named) == name);
        });
        found
    };
    let members = named_children(body);
    if members.iter().any(|member| member.kind() == "block" && sets(*member)) {
        return true;
    }
    let constructors: Vec<Node> = members
        .into_iter()
        .filter(|member| member.kind() == "constructor_declaration")
        .collect();
    !constructors.is_empty()
        && constructors.into_iter().all(|constructor| {
            super::super::classes::lines::delegates(constructor)
                || constructor.child_by_field_name("body").is_some_and(sets)
        })
}
