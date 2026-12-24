use super::{Lower, Types, base, children};
use crate::context::state::facts::{Body, Declared};
use crate::context::state::facts::{Field, Open, OwnerKind};
use crate::engine::source::{SourceFile, parent, walk};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

const INERT: &[&str] = &["derive", "cfg", "cfg_attr", "allow", "doc", "must_use", "non_exhaustive", "repr", "serde"];

fn attributes<'f>(file: &'f SourceFile, item: Node) -> Vec<&'f str> {
    let mut found = Vec::new();
    let mut current = item.prev_named_sibling();
    while let Some(node) = current.filter(|it| it.kind() == "attribute_item" || it.kind().ends_with("comment")) {
        if node.kind() == "attribute_item" {
            found.push(&file.text[node.byte_range()]);
        }
        current = node.prev_named_sibling();
    }
    found
}

pub fn tested(file: &SourceFile, item: Node) -> bool {
    let mut current = Some(item);
    while let Some(node) = current {
        if attributes(file, node).iter().any(|it| it.contains("cfg(test)")) {
            return true;
        }
        current = parent(node);
    }
    false
}

pub fn name(file: &SourceFile, item: Node) -> String {
    item.child_by_field_name("name").map_or_else(String::new, |it| file.text[it.byte_range()].to_string())
}

fn fields(item: Node) -> Vec<Node> {
    let body = item.child_by_field_name("body").filter(|body| body.kind() == "field_declaration_list");
    let listed = body.map(children).unwrap_or_default();
    listed.into_iter().filter(|it| it.kind() == "field_declaration").collect()
}

pub fn declared_types(file: &SourceFile, item: Node) -> HashMap<String, String> {
    fields(item)
        .into_iter()
        .map(|field| {
            let kind = field.child_by_field_name("type").map_or("", |it| &file.text[it.byte_range()]);
            (name(file, field), kind.to_string())
        })
        .collect()
}

fn children_elsewhere(file: &SourceFile) -> bool {
    let mut found = false;
    walk(file.tree.root_node(), |node| {
        let external = node.kind() == "mod_item" && node.child_by_field_name("body").is_none();
        found |= external && !tested(file, node);
    });
    found
}

fn open(file: &SourceFile, item: Node, field: Node, children_outside: bool) -> Option<Open> {
    let attributes = attributes(file, item);
    let known = |it: &&str| INERT.iter().any(|inert| it.trim_start_matches("#[").starts_with(inert));
    if children(field).iter().any(|it| it.kind() == "visibility_modifier") {
        Some(Open::Visible)
    } else if attributes.iter().any(|it| it.contains("Deserialize")) {
        Some(Open::Serialized)
    } else if !attributes.iter().all(known) {
        Some(Open::Annotated)
    } else {
        children_outside.then_some(Open::ChildModule)
    }
}

fn functions<'t>(file: &SourceFile, root: Node<'t>) -> Vec<(Node<'t>, Option<String>)> {
    let mut found = Vec::new();
    walk(root, |node| {
        if node.kind() != "function_item" || tested(file, node) {
            return;
        }
        let holder = parent(node).and_then(parent);
        if holder.is_some_and(|it| it.kind() == "block") {
            return;
        }
        let implemented = holder
            .filter(|it| it.kind() == "impl_item")
            .and_then(|it| it.child_by_field_name("type"))
            .map(|it| base(&file.text[it.byte_range()]).to_string());
        found.push((node, implemented));
    });
    found
}

fn names_any(text: &str, owner: &str, listed: &[Node], file: &SourceFile) -> bool {
    text.contains(owner) || listed.iter().any(|field| text.contains(&name(file, *field)))
}

pub struct Around<'t> {
    functions: Vec<(Node<'t>, Option<String>)>,
    children_outside: bool,
}

impl<'t> Around<'t> {
    pub fn of(file: &'t SourceFile) -> Around<'t> {
        Around { functions: functions(file, file.tree.root_node()), children_outside: children_elsewhere(file) }
    }
}

pub fn declared(file: &SourceFile, item: Node, types: &Types, around: &Around) -> Option<Declared> {
    let listed = fields(item);
    if listed.is_empty() {
        return None;
    }
    let owner = name(file, item);
    let mut lower = Lower {
        file,
        owner: owner.clone(),
        holder: None,
        fields: listed.iter().map(|field| name(file, *field)).collect(),
        types,
        scopes: Vec::new(),
        unstable: HashSet::new(),
        deferred: Vec::new(),
        method: String::new(),
        opened: HashMap::new(),
        shared: HashSet::new(),
        written: HashSet::new(),
        accounted: HashSet::new(),
    };
    let mut bodies = Vec::new();
    for (function, implemented) in around.functions.iter().cloned() {
        lower.holder = implemented.clone();
        if !lower.implementing() && !names_any(lower.text(function), &owner, &listed, file) {
            continue;
        }
        let body = lower.callable(function);
        let outside = !lower.implementing();
        let prefix = implemented.filter(|_| outside);
        let kept = body.filter(|body| !outside || super::super::facts::writes(&body.steps));
        bodies.extend(kept.map(|body| match prefix {
            Some(prefix) => Body { name: format!("{prefix}.{}", body.name), ..body },
            None => body,
        }));
    }
    bodies.append(&mut lower.deferred);
    for name in super::values::unaccounted(&lower) {
        lower.opened.entry(name).or_insert(Open::Unrecognised);
    }
    let fields = listed
        .iter()
        .map(|field| {
            let name = name(file, *field);
            let silent = !lower.written.contains(&name);
            let found = lower.opened.get(&name).copied().or(silent.then_some(Open::NeverWritten));
            Field {
                line: file.line(*field),
                declared: field.child_by_field_name("type").map_or("", |it| lower.text(it)).to_string(),
                initial: None,
                open: open(file, item, *field, around.children_outside).or(found),
                shared: lower.shared.contains(&name),
                name,
            }
        })
        .collect();
    Some(Declared { name: owner, kind: OwnerKind::Struct, line: file.line(item), extends: None, fields, bodies })
}

impl Lower<'_> {
    fn callable(&mut self, function: Node) -> Option<Body> {
        let name = self.text(function.child_by_field_name("name")?).to_string();
        let block = function.child_by_field_name("body")?;
        let line = self.file.line(function);
        self.scopes = vec![HashMap::new()];
        self.method = name.clone();
        let mut receiver = false;
        let mut parameters = 0;
        for parameter in function.child_by_field_name("parameters").map(children).unwrap_or_default() {
            receiver |= parameter.kind() == "self_parameter";
            if parameter.kind() == "parameter" {
                parameters += 1;
                let kind = parameter.child_by_field_name("type").map(|it| self.text(it).to_string());
                let pattern = parameter.child_by_field_name("pattern").map_or("", |it| self.text(it));
                self.declare(pattern.trim_start_matches("mut "), kind);
            }
        }
        self.unstable = super::values::unstable(self.file, block);
        let mut steps = Vec::new();
        self.tail(block, &mut steps);
        let construction = self.implementing() && !receiver && super::super::facts::writes(&steps);
        Some(Body { name, line, construction, parameters, steps, ..Body::default() })
    }
}
