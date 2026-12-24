use super::{Lower, kind, members, openness};
use crate::context::state::facts::{Body, Declared, Field, Open, OwnerKind, Step, Value, writes};
use crate::engine::source::{ParentTable, SourceFile, parent, walk};
use crate::java::helpers::{declarators, has_modifier};
use crate::java::types::scope::{FileScope, declared_name};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

fn default_value(declared: &str) -> Value {
    match declared {
        "boolean" => Value::False,
        "byte" | "short" | "int" | "long" | "float" | "double" => Value::Literal { text: "0".to_string() },
        "char" => Value::Default,
        _ => Value::Null,
    }
}

fn field_list(lower: &mut Lower, declaration: Node, project: bool) -> (Vec<Field>, Body) {
    let mut fields = Vec::new();
    let line = lower.file.line(declaration);
    let mut initial = Body { name: "<fields>".to_string(), line, construction: true, ..Body::default() };
    for item in members(declaration).into_iter().filter(|item| item.kind() == "field_declaration") {
        let declared = item.child_by_field_name("type").map_or("", |it| lower.text(it)).to_string();
        for declarator in declarators(item) {
            let Some(name) = declarator.child_by_field_name("name") else { continue };
            let name = lower.text(name).to_string();
            let value = declarator.child_by_field_name("value");
            let fixed = has_modifier(item, "final");
            if fixed && has_modifier(item, "static") && openness::immutable(&declared) {
                continue;
            }
            let start = match value {
                Some(value) => Some(lower.value(value)),
                None => (!fixed).then(|| default_value(&declared)),
            };
            if let (Some(value), Some(start)) = (value, &start) {
                lower.scopes = vec![HashMap::new()];
                lower.method = "<fields>".to_string();
                lower.expression(value, &mut initial.steps);
                let line = lower.file.line(declarator);
                let value = start.clone();
                initial.steps.push(Step::Write { field: name.clone(), line, value, other_instance: false });
                lower.written.insert(name.clone());
            }
            let open = openness::declared(lower.file, declaration, item, project);
            let line = lower.file.line(declarator);
            fields.push(Field { name, line, declared: declared.clone(), initial: start, open, shared: false });
        }
    }
    (fields, initial)
}

fn nested(lower: &mut Lower, declaration: Node, prefix: &str, out: &mut Vec<Body>) {
    for item in members(declaration) {
        if kind(item).is_some() {
            let file = lower.file;
            let name = item.child_by_field_name("name").map_or("", |it| &file.text[it.byte_range()]);
            let hidden: Vec<String> = members(item)
                .into_iter()
                .filter(|member| member.kind() == "field_declaration")
                .flat_map(declarators)
                .filter_map(|it| it.child_by_field_name("name"))
                .map(|it| file.text[it.byte_range()].to_string())
                .filter(|field| lower.fields.remove(field))
                .collect();
            nested(lower, item, &format!("{prefix}{name}."), out);
            lower.fields.extend(hidden);
        } else if !prefix.is_empty() {
            out.extend(lower.callable(item, prefix).map(|body| Body { deferred: true, ..body }));
        }
    }
}

fn outside(lower: &mut Lower, owner: Node, out: &mut Vec<Body>) {
    let mut top = owner;
    while let Some(holder) = parent(top) {
        if holder.kind() == "program" {
            break;
        }
        top = holder;
    }
    let private: Vec<String> = members(owner)
        .into_iter()
        .filter(|member| member.kind() == "field_declaration" && has_modifier(*member, "private"))
        .flat_map(declarators)
        .filter_map(|it| it.child_by_field_name("name"))
        .map(|it| lower.text(it).to_string())
        .collect();
    if private.is_empty() {
        return;
    }
    lower.foreign = true;
    let mut items = Vec::new();
    walk(top, |node| {
        let within = node.start_byte() >= owner.start_byte() && node.end_byte() <= owner.end_byte();
        if !within && kind(node).is_some() {
            items.extend(members(node));
        }
    });
    for item in items {
        let text = lower.text(item);
        if !private.iter().any(|field| text.contains(field.as_str())) {
            continue;
        }
        let prefix = parent(item)
            .and_then(parent)
            .and_then(|holder| holder.child_by_field_name("name"))
            .map_or_else(String::new, |name| format!("{}.", lower.text(name)));
        let before = lower.deferred.len();
        let body = lower.callable(item, &prefix).filter(|body| writes(&body.steps));
        let lambdas = lower.deferred.split_off(before);
        lower.deferred.extend(lambdas.into_iter().filter(|body| writes(&body.steps)));
        out.extend(body.map(|body| Body { deferred: true, ..body }));
    }
}

pub(super) struct Lowered {
    pub declared: Declared,
    pub full_name: Option<String>,
    pub range: (usize, usize),
    pub opened: HashMap<String, Open>,
    pub shared: HashSet<String>,
    pub written: HashSet<String>,
    pub accounted: HashSet<usize>,
}

impl Lowered {
    pub fn finish(self) -> Declared {
        let Lowered { mut declared, opened, shared, written, .. } = self;
        for field in &mut declared.fields {
            let found = opened.get(&field.name).copied();
            let silent = field.initial.is_some() && !written.contains(&field.name);
            field.open = field.open.or(found).or(silent.then_some(Open::NeverWritten));
            field.shared = shared.contains(&field.name) && !openness::immutable(&field.declared);
        }
        declared
    }
}

pub(super) struct Project<'p> {
    pub scope: &'p FileScope,
    pub targets: &'p HashMap<usize, String>,
}

fn one(file: &SourceFile, declaration: Node, kind: OwnerKind, project: Option<&Project>) -> Lowered {
    let name = declaration.child_by_field_name("name").map_or("", |it| &file.text[it.byte_range()]).to_string();
    let fields: HashSet<String> = members(declaration)
        .into_iter()
        .filter(|item| item.kind() == "field_declaration")
        .flat_map(declarators)
        .filter_map(|it| it.child_by_field_name("name"))
        .map(|it| file.text[it.byte_range()].to_string())
        .collect();
    let full_name = project.and_then(|project| declared_name(file, project.scope, declaration));
    let mut lower = Lower::new(file, name.clone(), fields);
    if let Some(project) = project {
        let mine = |target: &String| full_name.as_ref() == Some(target);
        lower.known = project.targets.iter().map(|(node, target)| (*node, mine(target))).collect();
        lower.accounted = lower.known.iter().filter(|(_, mine)| !**mine).map(|(node, _)| *node).collect();
    }
    let (fields, initial) = field_list(&mut lower, declaration, project.is_some());
    let mut bodies = vec![initial];
    let own = ["method_declaration", "constructor_declaration", "compact_constructor_declaration"];
    for item in members(declaration) {
        if own.contains(&item.kind()) || matches!(item.kind(), "static_initializer" | "block") {
            bodies.extend(lower.callable(item, ""));
        }
    }
    nested(&mut lower, declaration, "", &mut bodies);
    if project.is_none() {
        outside(&mut lower, declaration, &mut bodies);
    }
    bodies.append(&mut lower.deferred);
    if full_name.is_none() {
        for name in openness::unaccounted(&lower, declaration) {
            lower.opened.insert(name, Open::Unrecognised);
        }
    }
    let extends = declaration
        .child_by_field_name("superclass")
        .map(|clause| file.text[clause.byte_range()].trim_start_matches("extends").trim().to_string());
    let declared = Declared { name, kind, line: file.line(declaration), extends, fields, bodies };
    let Lower { opened, shared, written, accounted, .. } = lower;
    let range = (declaration.start_byte(), declaration.end_byte());
    Lowered { declared, full_name, range, opened, shared, written, accounted }
}

pub(super) fn lowered(file: &SourceFile, project: Option<&Project>) -> Vec<Lowered> {
    let _parents = ParentTable::of(file.tree.root_node());
    let mut found = Vec::new();
    walk(file.tree.root_node(), |node| {
        if let Some(kind) = kind(node) {
            found.push(one(file, node, kind, project));
        }
    });
    found
}
