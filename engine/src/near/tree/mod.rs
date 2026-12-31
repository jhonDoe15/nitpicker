mod read;
pub mod words;

pub use super::text::{compare_text, json_text};
pub use read::{RawNode, from_unit, from_unit_with, normalized, text};
use std::fmt::Write;
use std::sync::Arc;

pub type Text = Arc<str>;
pub type Tree = Arc<Node>;

#[derive(Clone, Default)]
pub struct Node {
    pub kind: &'static str,
    pub children: Vec<Tree>,
    pub value: Option<Text>,
    pub text: Option<Text>,
    pub item: Option<Text>,
    pub binding: Option<&'static str>,
    pub literal: Option<&'static str>,
    pub commutes: Option<bool>,
    /// Whether another thread can change what the node reads. No comparison of trees looks at it.
    pub unstable: bool,
    pub start: Option<i64>,
    pub end: Option<i64>,
}

const STATEMENTS: [&str; 13] = [
    "block",
    "if",
    "return",
    "throw",
    "break",
    "continue",
    "evaluate",
    "declare",
    "for",
    "while",
    "do",
    "foreach",
    "statement",
];
const EXPRESSIONS: [&str; 14] = [
    "name",
    "literal",
    "this",
    "binary",
    "unary",
    "update",
    "assign",
    "conditional",
    "call",
    "new",
    "member",
    "index",
    "lambda",
    "expression",
];

impl Node {
    pub fn is(&self, kind: &str) -> bool {
        self.kind == kind
    }

    pub fn value_is(&self, value: &str) -> bool {
        self.value.as_deref() == Some(value)
    }

    pub fn child(&self, index: usize) -> &Tree {
        self.children
            .get(index)
            .expect("near-duplicate tree: a node the tree shape guarantees is missing")
    }

    pub fn is_bound(&self) -> bool {
        self.is("name") && self.binding == Some("bound")
    }

    pub fn category(&self) -> &'static str {
        if STATEMENTS.contains(&self.kind) {
            "statement"
        } else if EXPRESSIONS.contains(&self.kind) {
            "expression"
        } else if self.is("type") {
            "type"
        } else {
            "structure"
        }
    }

    pub fn is_jump(&self) -> bool {
        matches!(self.kind, "return" | "throw" | "break" | "continue")
    }
}

pub fn is_jump(node: Option<&Tree>) -> bool {
    node.is_some_and(|node| node.is_jump())
}

pub fn make(kind: &'static str, children: Vec<Tree>) -> Node {
    Node {
        kind,
        children,
        ..Node::default()
    }
}

pub fn none() -> Tree {
    Arc::new(make("none", Vec::new()))
}

pub fn with_children(node: &Node, children: Vec<Tree>) -> Tree {
    Arc::new(Node {
        children,
        ..node.clone()
    })
}

/// The node with these children: the same node when they are its own.
pub fn rebuilt(node: &Tree, children: Vec<Tree>) -> Tree {
    let own = &node.children;
    if own.len() == children.len() && own.iter().zip(&children).all(|(one, other)| Arc::ptr_eq(one, other)) {
        return node.clone();
    }
    with_children(node, children)
}

pub fn spanning(mut node: Node, first: &Node, last: &Node) -> Tree {
    node.start = first.start;
    node.end = last.end;
    Arc::new(node)
}

pub fn same_tree(left: &Tree, right: &Tree) -> bool {
    Arc::ptr_eq(left, right)
        || (left.kind == right.kind
            && left.value == right.value
            && left.item == right.item
            && left.binding == right.binding
            && left.literal == right.literal
            && left.commutes == right.commutes
            && left.children.len() == right.children.len()
            && left
                .children
                .iter()
                .zip(&right.children)
                .all(|(one, other)| same_tree(one, other)))
}

pub fn size_of(node: &Node) -> usize {
    usize::from(!node.is("none")) + node.children.iter().map(|child| size_of(child)).sum::<usize>()
}

pub fn contains(node: &Tree, predicate: &dyn Fn(&Tree) -> bool, skip: &dyn Fn(&Tree) -> bool) -> bool {
    predicate(node) || (!skip(node) && node.children.iter().any(|child| contains(child, predicate, skip)))
}

pub fn pre_order<'a>(node: &'a Tree, nodes: &mut Vec<&'a Tree>) {
    nodes.push(node);
    for child in &node.children {
        pre_order(child, nodes);
    }
}

pub fn write_json(out: &mut String, node: &Node) {
    out.push_str("{\"kind\":");
    json_text(out, Some(node.kind));
    out.push_str(",\"children\":[");
    for (index, child) in node.children.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        write_json(out, child);
    }
    out.push(']');
    for (name, field) in [
        ("value", node.value.as_deref()),
        ("text", node.text.as_deref()),
        ("item", node.item.as_deref()),
        ("binding", node.binding),
        ("literal", node.literal),
    ] {
        if field.is_some() {
            write!(out, ",\"{name}\":").expect("write");
            json_text(out, field);
        }
    }
    if let Some(commutes) = node.commutes {
        write!(out, ",\"commutes\":{commutes}").expect("write");
    }
    for (name, field) in [("start", node.start), ("end", node.end)] {
        if let Some(field) = field {
            write!(out, ",\"{name}\":{field}").expect("write");
        }
    }
    out.push('}');
}
