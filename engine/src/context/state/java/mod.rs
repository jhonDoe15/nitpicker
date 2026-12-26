mod checks;
mod expressions;
mod openness;
mod owners;
pub mod project;
mod statements;
mod values;

use super::facts::{Body, Declared, Open, OwnerKind, Step};
use crate::engine::source::{SourceFile, named_children, walk};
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
    targets: Option<&'f HashMap<usize, String>>,
    full_name: Option<String>,
}

pub fn of(file: &SourceFile) -> Vec<Declared> {
    owners::lowered(file, None)
        .into_iter()
        .map(owners::Lowered::finish)
        .collect()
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
    let Some(body) = declaration.child_by_field_name("body") else {
        return Vec::new();
    };
    named_children(body)
        .into_iter()
        .flat_map(|item| match item.kind() {
            "enum_body_declarations" => named_children(item),
            _ => vec![item],
        })
        .collect()
}

impl<'f> Lower<'f> {
    fn new(file: &'f SourceFile, owner: String, fields: HashSet<String>) -> Self {
        Lower {
            file,
            owner,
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
            targets: None,
            full_name: None,
        }
    }

    fn known(&self, node: Node) -> Option<bool> {
        let target = self.targets?.get(&node.id())?;
        Some(self.full_name.as_ref() == Some(target))
    }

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
        let mut body = Body {
            name,
            line,
            construction,
            steps,
            ..Body::default()
        };
        self.method = body.name.clone();
        self.statement(node, &mut body.steps);
        body
    }

    fn callable(&mut self, item: Node, prefix: &str) -> Option<Body> {
        let callables = [
            "method_declaration",
            "constructor_declaration",
            "compact_constructor_declaration",
        ];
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
        let parameters = item
            .child_by_field_name("parameters")
            .map_or(0, |list| list.named_child_count());
        let body = self.body(
            format!("{prefix}{name}"),
            self.file.line(item),
            construction,
            block,
            Vec::new(),
        );
        let plain = expressions::uses::plain_parameters(self.file, item, block);
        let tested = expressions::uses::tested(self.file, block);
        Some(Body {
            parameters,
            plain,
            tested,
            ..body
        })
    }

    fn parameters(&mut self, item: Node) {
        let Some(parameters) = item.child_by_field_name("parameters") else {
            return;
        };
        for parameter in named_children(parameters) {
            if let Some(name) = parameter.child_by_field_name("name") {
                let declared = parameter
                    .child_by_field_name("type")
                    .map(|it| self.text(it).to_string());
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
