mod checks;
mod expressions;
mod owners;
pub mod project;
mod statements;
mod values;

use super::facts::{Body, Declared};
use crate::typescript::ParsedFile;
use crate::typescript::lines::LineTable;
use crate::typescript::rules::support::view::{Node, View};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
struct Lower<'a> {
    text: &'a str,
    owner: String,
    fields: HashSet<String>,
    setters: HashMap<String, String>,
    component: bool,
    functions: HashSet<String>,
    scopes: Vec<HashSet<String>>,
    unstable: HashSet<String>,
    deferred: Vec<Body>,
    method: String,
    shared: HashSet<String>,
    written: HashSet<String>,
    passed: HashSet<String>,
    reflective: bool,
    accounted: HashSet<u32>,
    whole: bool,
    outside: HashSet<String>,
    foreign: bool,
    known: HashMap<u32, bool>,
    lines: Option<&'a LineTable>,
}

impl<'a> Lower<'a> {
    fn line(&self, node: Node) -> usize {
        self.lines.map_or(0, |lines| lines.line(node.start()) as usize)
    }

    fn source(&self, node: Node) -> &'a str {
        &self.text[node.start() as usize..node.end() as usize]
    }

    fn declare(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string());
        }
    }

    fn local(&self, name: &str) -> bool {
        self.scopes.iter().any(|scope| scope.contains(name))
    }
}

fn written(node: Node) -> bool {
    let Some(holder) = node.parent() else { return false };
    let is = |field: &str| holder.node(field) == Some(node);
    match holder.kind() {
        "AssignmentExpression" | "ForOfStatement" | "ForInStatement" => is("left"),
        "UpdateExpression" => true,
        "UnaryExpression" => holder.text("operator").is_some_and(|it| it == "delete"),
        "ArrayPattern" | "ObjectPattern" | "RestElement" => written(holder),
        "AssignmentPattern" => is("left") && written(holder),
        "Property" => is("value") && holder.parent().is_some_and(|it| it.is("ObjectPattern")) && written(holder),
        "MemberExpression" if is("object") => {
            let name = holder
                .node("property")
                .and_then(|it| it.text("name"))
                .unwrap_or_default();
            let called = holder.parent().is_some_and(|call| call.is("CallExpression"));
            written(holder) || (called && expressions::MUTATING.contains(&name.as_ref()))
        }
        "ParenthesizedExpression" | "TSAsExpression" | "TSNonNullExpression" | "TSSatisfiesExpression" => {
            written(holder)
        }
        _ => false,
    }
}

impl Lower<'_> {
    fn unaccounted(&self, owner: Node) -> HashSet<String> {
        let mut found = HashSet::new();
        for node in owner.descendants() {
            let name = match node.kind() {
                "Identifier" if self.component => node.text("name").map(Cow::into_owned),
                "MemberExpression" if !self.component && !node.flag("computed") => {
                    let property = node.node("property");
                    let private = property.is_some_and(|it| it.is("PrivateIdentifier"));
                    property
                        .and_then(|it| it.text("name"))
                        .map(|name| if private { format!("#{name}") } else { name.into_owned() })
                }
                _ => None,
            };
            let unlisted = |name: &String| {
                let checked = self.fields.contains(name) && !self.outside.contains(name);
                checked && !self.accounted.contains(&node.index)
            };
            if let Some(name) = name.filter(unlisted).filter(|_| written(node)) {
                found.insert(name);
            }
        }
        found
    }
}

fn ordered(node: Node) -> Vec<Node> {
    let mut children = node.children();
    children.sort_by_key(Node::start);
    children
}

pub fn of(file: &ParsedFile) -> Vec<Declared> {
    let view = View::of(file.program, file.halves);
    let mut found = Vec::new();
    for node in view.nodes() {
        let lower = Lower {
            text: file.text,
            lines: Some(&file.lines),
            ..Lower::default()
        };
        match node.kind() {
            "ClassDeclaration" | "ClassExpression" => found.push(owners::class(lower, node)),
            "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression" => {
                found.extend(owners::component(lower, node));
            }
            _ => {}
        }
    }
    found
}
