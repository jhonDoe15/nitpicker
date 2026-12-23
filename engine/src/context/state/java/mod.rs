mod checks;
mod expressions;
mod openness;
mod statements;
mod values;

use super::facts::{Body, Declared, Step, writes};
use super::facts::{Field, Open, OwnerKind, Value};
use crate::engine::source::{ParentTable, SourceFile, named_children, parent, walk};
use crate::java::helpers::{declarators, has_modifier};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

struct Lower<'f> {
    file: &'f SourceFile,
    owner: String,
    fields: HashSet<String>,
    scopes: Vec<HashMap<String, Option<String>>>,
    unstable: HashSet<String>,
    deferred: Vec<Body>,
    method: String,
    opened: HashMap<String, Open>,
    shared: HashSet<String>,
    written: HashSet<String>,
    foreign: bool,
    accounted: HashSet<usize>,
}

fn kind(node: Node) -> Option<OwnerKind> {
    Some(match node.kind() {
        "class_declaration" => OwnerKind::Class,
        "enum_declaration" => OwnerKind::Enum,
        "record_declaration" => OwnerKind::Record,
        _ => return None,
    })
}

fn members(declaration: Node) -> Vec<Node> {
    let Some(body) = declaration.child_by_field_name("body") else { return Vec::new() };
    named_children(body)
        .into_iter()
        .flat_map(|item| match item.kind() {
            "enum_body_declarations" => named_children(item),
            _ => vec![item],
        })
        .collect()
}

fn default_value(declared: &str) -> Value {
    match declared {
        "boolean" => Value::False,
        "byte" | "short" | "int" | "long" | "float" | "double" => Value::Literal { text: "0".to_string() },
        "char" => Value::Default,
        _ => Value::Null,
    }
}

impl<'f> Lower<'f> {
    fn text(&self, node: Node) -> &'f str {
        let file = self.file;
        &file.text[node.byte_range()]
    }

    fn declare(&mut self, name: &str, declared: Option<String>) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), declared);
        }
    }

    fn local(&self, name: &str) -> Option<&Option<String>> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    fn body(&mut self, name: String, line: usize, construction: bool, node: Node, steps: Vec<Step>) -> Body {
        let mut body = Body { name, line, construction, steps, ..Body::default() };
        self.method = body.name.clone();
        self.statement(node, &mut body.steps);
        body
    }

    fn callable(&mut self, item: Node, prefix: &str) -> Option<Body> {
        let callables = ["method_declaration", "constructor_declaration", "compact_constructor_declaration"];
        if !callables.contains(&item.kind()) && !matches!(item.kind(), "static_initializer" | "block") {
            return None;
        }
        let construction = item.kind() != "method_declaration";
        let name = match item.kind() {
            "method_declaration" => self.text(item.child_by_field_name("name")?).to_string(),
            "static_initializer" => "<static>".to_string(),
            "block" => "<block>".to_string(),
            _ => "<init>".to_string(),
        };
        let block = match item.kind() {
            "block" => item,
            "static_initializer" => named_children(item).into_iter().next()?,
            _ => item.child_by_field_name("body")?,
        };
        self.scopes = vec![HashMap::new()];
        self.parameters(item);
        self.unstable = unstable(self.file, block);
        let parameters = item.child_by_field_name("parameters").map_or(0, |list| list.named_child_count());
        let body = self.body(format!("{prefix}{name}"), self.file.line(item), construction, block, Vec::new());
        Some(Body { parameters, ..body })
    }

    fn parameters(&mut self, item: Node) {
        let Some(parameters) = item.child_by_field_name("parameters") else { return };
        for parameter in named_children(parameters) {
            if let Some(name) = parameter.child_by_field_name("name") {
                let declared = parameter.child_by_field_name("type").map(|it| self.text(it).to_string());
                let name = self.text(name);
                self.declare(name, declared);
            }
        }
    }
}

fn unstable(file: &SourceFile, block: Node) -> HashSet<String> {
    let mut names = HashSet::new();
    walk(block, |node| {
        let target = match node.kind() {
            "assignment_expression" => node.child_by_field_name("left"),
            "update_expression" => node.named_child(0),
            _ => None,
        };
        if let Some(target) = target.filter(|target| target.kind() == "identifier") {
            names.insert(file.text[target.byte_range()].to_string());
        }
    });
    names
}

fn field_list(lower: &mut Lower, declaration: Node) -> (Vec<Field>, Body) {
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
            let open = openness::declared(lower.file, declaration, item);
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

fn declared(file: &SourceFile, declaration: Node, kind: OwnerKind) -> Declared {
    let name = declaration.child_by_field_name("name").map_or("", |it| &file.text[it.byte_range()]).to_string();
    let fields: HashSet<String> = members(declaration)
        .into_iter()
        .filter(|item| item.kind() == "field_declaration")
        .flat_map(declarators)
        .filter_map(|it| it.child_by_field_name("name"))
        .map(|it| file.text[it.byte_range()].to_string())
        .collect();
    let mut lower = Lower {
        file,
        owner: name.clone(),
        fields,
        scopes: Vec::new(),
        unstable: HashSet::new(),
        deferred: Vec::new(),
        method: String::new(),
        opened: HashMap::new(),
        shared: HashSet::new(),
        written: HashSet::new(),
        foreign: false,
        accounted: HashSet::new(),
    };
    let (mut fields, initial) = field_list(&mut lower, declaration);
    let mut bodies = vec![initial];
    let own = ["method_declaration", "constructor_declaration", "compact_constructor_declaration"];
    for item in members(declaration) {
        if own.contains(&item.kind()) || matches!(item.kind(), "static_initializer" | "block") {
            bodies.extend(lower.callable(item, ""));
        }
    }
    nested(&mut lower, declaration, "", &mut bodies);
    outside(&mut lower, declaration, &mut bodies);
    bodies.append(&mut lower.deferred);
    for name in openness::unaccounted(&lower, declaration) {
        lower.opened.insert(name, Open::Unrecognised);
    }
    for field in &mut fields {
        let found = lower.opened.get(&field.name).copied();
        let silent = field.initial.is_some() && !lower.written.contains(&field.name);
        field.open = field.open.or(found).or(silent.then_some(Open::NeverWritten));
        field.shared = lower.shared.contains(&field.name) && !openness::immutable(&field.declared);
    }
    let extends = declaration
        .child_by_field_name("superclass")
        .map(|clause| file.text[clause.byte_range()].trim_start_matches("extends").trim().to_string());
    Declared { name, kind, line: file.line(declaration), extends, fields, bodies }
}

pub fn of(file: &SourceFile) -> Vec<Declared> {
    let _parents = ParentTable::of(file.tree.root_node());
    let mut found = Vec::new();
    walk(file.tree.root_node(), |node| {
        if let Some(kind) = kind(node) {
            found.push(declared(file, node, kind));
        }
    });
    found
}
