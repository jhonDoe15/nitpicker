mod checks;
mod expressions;
mod owners;
mod statements;
mod values;

use super::steps::{Body, Declared};
use crate::typescript::ParsedFile;
use crate::typescript::lines::LineTable;
use crate::typescript::rules::support::view::{Node, View};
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

fn ordered(node: Node) -> Vec<Node> {
    let mut children = node.children();
    children.sort_by_key(Node::start);
    children
}

pub fn of(file: &ParsedFile) -> Vec<Declared> {
    let view = View::of(file.program, file.halves);
    let mut found = Vec::new();
    for node in view.nodes() {
        let lower = Lower { text: file.text, lines: Some(&file.lines), ..Lower::default() };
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
