use crate::context::state::facts::{Body, Open, writes};
use crate::context::state::java::Lower;
use crate::context::state::java::expressions::escapes;
use crate::engine::source::{SourceFile, parent};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

#[derive(Default)]
pub struct External {
    pub bodies: Vec<Body>,
    pub opened: HashMap<String, Open>,
    pub shared: HashSet<String>,
    pub written: HashSet<String>,
    pub accounted: HashSet<usize>,
}

pub struct Hit<'t> {
    pub node: Node<'t>,
    pub name: String,
}

fn member(node: Node) -> Option<Node> {
    let mut current = Some(node);
    let mut found = None;
    while let Some(at) = current {
        let block = at.kind() == "block" && parent(at).is_some_and(|holder| holder.kind() == "class_body");
        let callable = matches!(
            at.kind(),
            "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" | "static_initializer"
        );
        if callable || block {
            found = Some(at);
        }
        current = parent(at);
    }
    found
}

fn holder_name<'f>(file: &'f SourceFile, item: Node) -> &'f str {
    let mut current = parent(item);
    while let Some(at) = current {
        if at.kind().ends_with("_declaration") {
            return at.child_by_field_name("name").map_or("", |name| file.text_of(name));
        }
        current = parent(at);
    }
    ""
}

fn inside(node: Node, range: Option<(usize, usize)>) -> bool {
    range.is_some_and(|(start, end)| node.start_byte() >= start && node.end_byte() <= end)
}

pub struct Owner<'a> {
    pub name: &'a str,
    pub full_name: &'a str,
    pub path: Option<&'a str>,
    pub declaration: Option<(usize, usize)>,
}

pub fn of<'f>(file: &'f SourceFile, targets: &'f HashMap<usize, String>, owner: &Owner, hits: &[Hit]) -> External {
    let fields = hits.iter().map(|hit| hit.name.clone()).collect();
    let mut lower = Lower::new(file, owner.name.to_string(), fields);
    lower.foreign = true;
    lower.targets = Some(targets);
    lower.full_name = Some(owner.full_name.to_string());
    let (mut bodies, mut seen) = (Vec::new(), HashSet::new());
    for hit in hits {
        if escapes(file, hit.node) {
            lower.shared.insert(hit.name.clone());
        }
        if inside(hit.node, owner.declaration) {
            continue;
        }
        let Some(item) = member(hit.node).filter(|item| seen.insert(item.id())) else {
            continue;
        };
        let prefix = format!("{}.", holder_name(file, item));
        bodies.extend(lower.callable(item, &prefix));
        bodies.append(&mut lower.deferred);
    }
    bodies.retain(|body| writes(&body.steps));
    for body in &mut bodies {
        body.construction = false;
        body.deferred = true;
        body.file = owner.path.map(str::to_string);
    }
    let Lower {
        opened,
        shared,
        written,
        accounted,
        ..
    } = lower;
    External {
        bodies,
        opened,
        shared,
        written,
        accounted,
    }
}
