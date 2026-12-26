//! Builds the tree: the nodes under construction and the shared ways to add one and to give it attributes.
mod declarations;
mod expressions;
mod modifiers;
mod statements;
mod types;
mod unit;

use super::{PNode, ROOT, Value, engine_only};
use crate::engine::source::{SourceFile, children};
use crate::java::pmd::xpath::attributes;
use crate::java::types::scope::Resolver;
use std::collections::HashSet;
use tree_sitter::Node;

pub struct Builder<'a, 't> {
    file: &'a SourceFile,
    resolver: &'a Resolver<'a>,
    pub nodes: Vec<PNode<'t>>,
    compact: bool,
    /// Names before a dot that PMD does not see as variables, by where they start.
    denied: HashSet<usize>,
    /// Names before a dot that only a pattern variable of the type resolver makes a variable, by where they start.
    pub tentative: Vec<usize>,
}

/// What the id of a variable says about it.
#[derive(Clone, Copy)]
pub struct Marks {
    visibility: &'static str,
    is_field: bool,
    is_static: bool,
    is_final: bool,
}

impl Marks {
    /// The marks of a variable that is no field.
    fn local(visibility: &'static str, is_final: bool) -> Marks {
        Marks {
            visibility,
            is_field: false,
            is_static: false,
            is_final,
        }
    }
}

fn flag(value: bool) -> Value {
    Value::Flag(value)
}

fn text(value: &str) -> Value {
    Value::Text(std::sync::Arc::from(value))
}

fn count(value: usize) -> Value {
    Value::Whole(value as i64)
}

fn list(values: &[&str]) -> Value {
    Value::List(values.iter().map(ToString::to_string).collect())
}

fn fields<'t>(node: Node<'t>, name: &str) -> Vec<Node<'t>> {
    let mut cursor = node.walk();
    node.children_by_field_name(name, &mut cursor).collect()
}

fn find<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    children(node).into_iter().find(|kid| kid.kind() == kind)
}

/// Whether a child is part of the code itself: no keyword or sign, and no comment.
fn is_code(node: Node) -> bool {
    node.is_named() && !node.kind().ends_with("comment")
}

fn is_annotation(node: Node) -> bool {
    matches!(node.kind(), "marker_annotation" | "annotation")
}

fn range(node: Node) -> (usize, usize) {
    (node.start_byte(), node.end_byte())
}

impl<'a, 't> Builder<'a, 't> {
    pub fn new(file: &'a SourceFile, resolver: &'a Resolver<'a>, denied: HashSet<usize>) -> Builder<'a, 't> {
        Builder {
            file,
            resolver,
            nodes: Vec::new(),
            compact: false,
            denied,
            tentative: Vec::new(),
        }
    }

    /// PMD's lexer reads `>>` as one token, and a type that ends inside it ends where the token ends.
    pub fn end_types_where_their_token_ends(&mut self) {
        let bytes = self.file.text.as_bytes();
        for node in &mut self.nodes {
            if node.end > 0 && bytes.get(node.end - 1) == Some(&b'>') && node.report.is_none() {
                while bytes.get(node.end) == Some(&b'>') {
                    node.end += 1;
                }
            }
        }
    }

    fn open(&mut self, parent: u32, name: &'static str, source: Option<Node<'t>>, start: usize, end: usize) -> u32 {
        let id = self.nodes.len() as u32;
        self.nodes.push(PNode {
            name,
            parent,
            children: Vec::new(),
            source,
            start,
            end,
            report: None,
            attributes: Vec::new(),
        });
        if parent != ROOT {
            self.node(parent).children.push(id);
        }
        id
    }

    fn at(&mut self, parent: u32, name: &'static str, node: Node<'t>) -> u32 {
        self.open(parent, name, Some(node), node.start_byte(), node.end_byte())
    }

    /// A node from the first to the last of these parts, which stands for none of them; nothing without parts.
    fn around(&mut self, parent: u32, name: &'static str, parts: &[Node<'t>]) -> Option<u32> {
        let (first, last) = (parts.first()?, parts.last()?);
        Some(self.open(parent, name, None, first.start_byte(), last.end_byte()))
    }

    /// The id of a variable, its name together with the dimensions after it.
    fn variable(&mut self, parent: u32, name: Node<'t>, dimensions: Option<Node<'t>>, marks: Marks) -> u32 {
        let end = dimensions.unwrap_or(name).end_byte();
        let id = self.open(parent, "VariableId", Some(name), name.start_byte(), end);
        self.set(id, "Name", text(self.text(name)));
        self.set(id, "Field", flag(marks.is_field));
        self.set(id, "Static", flag(marks.is_static));
        self.set(id, "Final", flag(marks.is_final));
        self.set(id, "Visibility", text(marks.visibility));
        id
    }

    fn node(&mut self, id: u32) -> &mut PNode<'t> {
        &mut self.nodes[id as usize]
    }

    fn set(&mut self, id: u32, key: &'static str, value: Value) {
        let name = self.nodes[id as usize].name;
        debug_assert!(
            engine_only(key) || !attributes::pmd_lacks(name, key),
            "{name} has no @{key} in PMD"
        );
        debug_assert!(
            !attributes::listed_as_unrecorded(name, key),
            "take {name} @{key} off unrecorded.txt"
        );
        let attributes = &mut self.nodes[id as usize].attributes;
        match attributes.iter_mut().find(|(known, _)| *known == key) {
            Some(slot) => slot.1 = value,
            None => attributes.push((key, value)),
        }
    }

    fn set_flags(&mut self, id: u32, flags: &[(&'static str, bool)]) {
        for (key, value) in flags {
            self.set(id, key, flag(*value));
        }
    }

    /// Sets the name of a node, which is its image too.
    fn set_name(&mut self, id: u32, name: &str) {
        self.set(id, "Name", text(name));
        self.set(id, "Image", text(name));
    }

    fn set_size(&mut self, id: u32) {
        let size = self.nodes[id as usize].children.len();
        self.set(id, "Size", count(size));
    }

    fn get(&self, id: u32, key: &str) -> Option<&Value> {
        self.nodes[id as usize]
            .attributes
            .iter()
            .find(|(known, _)| *known == key)
            .map(|(_, value)| value)
    }

    fn is(&self, id: u32, key: &str) -> bool {
        self.get(id, key) == Some(&Value::Flag(true))
    }

    fn text(&self, node: Node) -> &'a str {
        self.file.text_of(node)
    }

    /// The text of a node without its white space, as a dotted name may be written over several lines.
    fn joined(&self, node: Node) -> String {
        self.text(node).split_whitespace().collect()
    }
}
