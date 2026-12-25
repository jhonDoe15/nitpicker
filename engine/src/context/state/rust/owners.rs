use super::{Lower, Types, base, children};
use crate::context::state::facts::{Body, Declared, Step};
use crate::context::state::facts::{Field, Open, OwnerKind, Value};
use crate::engine::source::{SourceFile, parent, walk};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

const INERT: &[&str] = &[
    "derive",
    "cfg",
    "cfg_attr",
    "allow",
    "doc",
    "must_use",
    "non_exhaustive",
    "repr",
    "serde",
];

pub fn attributes<'f>(file: &'f SourceFile, item: Node) -> Vec<&'f str> {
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
    item.child_by_field_name("name")
        .map_or_else(String::new, |it| file.text[it.byte_range()].to_string())
}

fn fields(item: Node) -> Vec<Node> {
    let body = item
        .child_by_field_name("body")
        .filter(|body| body.kind() == "field_declaration_list");
    let listed = body.map(children).unwrap_or_default();
    listed
        .into_iter()
        .filter(|it| it.kind() == "field_declaration")
        .collect()
}

pub fn declared_types(file: &SourceFile, item: Node) -> HashMap<String, String> {
    fields(item)
        .into_iter()
        .map(|field| {
            let kind = field
                .child_by_field_name("type")
                .map_or("", |it| &file.text[it.byte_range()]);
            (name(file, field), kind.to_string())
        })
        .collect()
}

pub fn outside_modules<'t>(file: &SourceFile, root: Node<'t>) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    walk(root, |node| {
        let external = node.kind() == "mod_item" && node.child_by_field_name("body").is_none();
        if external && !tested(file, node) {
            found.push(node);
        }
    });
    found
}

pub fn shown(field: Node) -> bool {
    children(field).iter().any(|it| it.kind() == "visibility_modifier")
}

pub struct Reach<'r> {
    pub kept: &'r dyn Fn(&str) -> bool,
    pub children_outside: bool,
}

fn open(file: &SourceFile, item: Node, field: Node, reach: &Reach) -> Option<Open> {
    let attributes = attributes(file, item);
    let known = |it: &&str| INERT.iter().any(|inert| it.trim_start_matches("#[").starts_with(inert));
    if shown(field) && (reach.kept)(&name(file, field)) {
        Some(Open::Visible)
    } else if attributes.iter().any(|it| it.contains("Deserialize")) {
        Some(Open::Serialized)
    } else if !attributes.iter().all(known) {
        Some(Open::Annotated)
    } else {
        reach.children_outside.then_some(Open::ChildModule)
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

#[derive(Default)]
pub struct Found {
    pub bodies: Vec<Body>,
    pub written: HashSet<String>,
    pub opened: HashMap<String, Open>,
    pub shared: HashSet<String>,
}

impl Found {
    pub fn join(&mut self, other: Found) {
        self.bodies.extend(other.bodies);
        self.written.extend(other.written);
        self.shared.extend(other.shared);
        for (field, reason) in other.opened {
            self.opened.entry(field).or_insert(reason);
        }
    }
}

pub struct Target<'r> {
    pub owner: &'r str,
    pub fields: Vec<String>,
    pub types: &'r Types,
    pub foreign: bool,
}

pub struct Code<'t> {
    pub functions: Vec<(Node<'t>, Option<String>)>,
    pub places: Vec<Node<'t>>,
}

const PLACES: &[&str] = &[
    "field_expression",
    "struct_pattern",
    "struct_expression",
    "macro_invocation",
    "macro_definition",
];

pub fn code<'t>(file: &SourceFile, root: Node<'t>) -> Code<'t> {
    let mut places = Vec::new();
    walk(root, |node| {
        if PLACES.contains(&node.kind()) {
            places.push(node);
        }
    });
    Code {
        functions: functions(file, root),
        places,
    }
}

pub fn visit(file: &SourceFile, target: Target, code: &Code) -> Found {
    let Target {
        owner,
        fields,
        types,
        foreign,
    } = target;
    let mut lower = Lower {
        file,
        owner: owner.to_string(),
        holder: None,
        fields,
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
    for (function, implemented) in code.functions.iter().cloned() {
        lower.holder = implemented.clone();
        let text = lower.text(function);
        if !lower.implementing() && !text.contains(owner) && !lower.fields.iter().any(|it| text.contains(it)) {
            continue;
        }
        let body = lower.callable(function);
        let outside = !lower.implementing();
        let prefix = implemented.filter(|_| outside);
        let kept = body.filter(|body| !outside || crate::context::state::facts::writes(&body.steps));
        let kept = kept.map(|body| Body {
            deferred: foreign && outside,
            ..body
        });
        bodies.extend(kept.map(|body| match prefix {
            Some(prefix) => Body {
                name: format!("{prefix}.{}", body.name),
                ..body
            },
            None => body,
        }));
    }
    bodies.append(&mut lower.deferred);
    for name in super::values::unaccounted(&lower, &code.places) {
        lower.opened.entry(name).or_insert(Open::Unrecognised);
    }
    super::macros::sweep(&mut lower, &code.places);
    Found {
        bodies,
        written: lower.written,
        opened: lower.opened,
        shared: lower.shared,
    }
}

fn defaulted(file: &SourceFile, item: Node, names: &[String]) -> Option<Body> {
    let derived =
        |it: &&str| it.starts_with("#[derive") && it.split(|c: char| !c.is_alphanumeric()).any(|w| w == "Default");
    attributes(file, item).iter().any(derived).then(|| {
        let line = file.line(item);
        let write = |field: &String| {
            let field = field.clone();
            Step::Write {
                field,
                line,
                value: Value::Default,
                other_instance: false,
            }
        };
        let steps = names.iter().map(write).collect();
        Body {
            name: "<default>".to_string(),
            line,
            construction: true,
            steps,
            ..Body::default()
        }
    })
}

fn interior(file: &SourceFile, field: Node) -> bool {
    let kind = field
        .child_by_field_name("type")
        .map_or("", |it| &file.text[it.byte_range()]);
    ["Cell<", "Mutex", "RwLock", "Atomic", "OnceLock", "LazyLock"]
        .iter()
        .any(|it| kind.contains(it))
}

pub fn declared(file: &SourceFile, item: Node, reach: &Reach, mut found: Found) -> Option<Declared> {
    let listed = fields(item);
    if listed.is_empty() {
        return None;
    }
    let owner = name(file, item);
    let names: Vec<String> = listed.iter().map(|field| name(file, *field)).collect();
    if let Some(body) = defaulted(file, item, &names) {
        found.written.extend(names.iter().cloned());
        found.bodies.insert(0, body);
    }
    let fields = listed
        .iter()
        .zip(names)
        .map(|(field, name)| {
            let silent = !found.written.contains(&name);
            let written = found
                .opened
                .get(&name)
                .copied()
                .or(silent.then_some(Open::NeverWritten));
            Field {
                line: file.line(*field),
                declared: field
                    .child_by_field_name("type")
                    .map_or("", |it| &file.text[it.byte_range()])
                    .to_string(),
                initial: None,
                open: open(file, item, *field, reach).or(written),
                shared: found.shared.contains(&name) || interior(file, *field),
                name,
            }
        })
        .collect();
    let bodies = found.bodies;
    Some(Declared {
        name: owner,
        kind: OwnerKind::Struct,
        line: file.line(item),
        extends: None,
        fields,
        bodies,
    })
}

pub fn names(file: &SourceFile, item: Node) -> Vec<(String, bool)> {
    fields(item)
        .into_iter()
        .map(|field| (name(file, field), shown(field)))
        .collect()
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
        for parameter in function
            .child_by_field_name("parameters")
            .map(children)
            .unwrap_or_default()
        {
            receiver |= parameter.kind() == "self_parameter";
            if parameter.kind() == "parameter" {
                parameters += 1;
                let kind = parameter
                    .child_by_field_name("type")
                    .map(|it| self.text(it).to_string());
                let pattern = parameter.child_by_field_name("pattern").map_or("", |it| self.text(it));
                self.declare(pattern.trim_start_matches("mut "), kind);
            }
        }
        self.unstable = super::values::unstable(self.file, block);
        let mut steps = Vec::new();
        self.tail(block, &mut steps);
        let construction = self.implementing() && !receiver && super::super::facts::writes(&steps);
        Some(Body {
            name,
            line,
            construction,
            parameters,
            steps,
            ..Body::default()
        })
    }
}
