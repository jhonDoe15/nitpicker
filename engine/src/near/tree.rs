pub use super::text::{compare_text, json_text};
use crate::near::units::TreeNode;
use serde::Deserialize;
use std::collections::HashMap;
use std::fmt::Write;
use std::sync::Arc;

pub type Text = Arc<str>;
pub type Tree = Arc<Node>;

#[derive(Clone, Default)]
pub struct Node {
    pub kind: Text,
    pub children: Vec<Tree>,
    pub value: Option<Text>,
    pub text: Option<Text>,
    pub item: Option<Text>,
    pub binding: Option<Text>,
    pub literal: Option<Text>,
    pub commutes: Option<bool>,
    pub start: Option<i64>,
    pub end: Option<i64>,
}

#[derive(Deserialize)]
pub struct RawNode {
    kind: String,
    #[serde(default)]
    children: Vec<RawNode>,
    #[serde(default, deserialize_with = "strict")]
    value: Option<String>,
    #[serde(default, deserialize_with = "strict")]
    text: Option<String>,
    #[serde(default, deserialize_with = "strict")]
    item: Option<String>,
    #[serde(default, deserialize_with = "strict")]
    binding: Option<String>,
    #[serde(default, deserialize_with = "strict")]
    literal: Option<String>,
    #[serde(default, deserialize_with = "strict")]
    commutes: Option<bool>,
    #[serde(default, deserialize_with = "strict")]
    start: Option<i64>,
    #[serde(default, deserialize_with = "strict")]
    end: Option<i64>,
}

fn strict<'de, D: serde::Deserializer<'de>, Value: Deserialize<'de>>(input: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(input).map(Some)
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

fn arity(kind: &str) -> Option<usize> {
    Some(match kind {
        "function" | "if" | "declare" | "conditional" => 3,
        "parameter" | "while" | "do" | "binary" | "assign" | "index" | "lambda" => 2,
        "return" | "throw" | "evaluate" | "unary" | "update" | "member" => 1,
        "for" | "foreach" => 4,
        "break" | "continue" | "name" | "literal" | "this" | "type" | "none" => 0,
        _ => return None,
    })
}

fn block_slots(kind: &str) -> &'static [usize] {
    match kind {
        "if" | "while" => &[1],
        "for" => &[0, 2, 3],
        "do" => &[0],
        "foreach" => &[3],
        "function" => &[2],
        _ => &[],
    }
}

pub fn from_unit(node: &TreeNode) -> Tree {
    from_unit_with(node, &HashMap::new())
}

/// `from_unit`, where a free name of the map stands for what the map says.
pub fn from_unit_with(node: &TreeNode, names: &HashMap<String, String>) -> Tree {
    let free = node.text.as_ref().filter(|_| node.binding == Some("free"));
    let raw = RawNode {
        kind: node.kind.to_string(),
        children: Vec::new(),
        value: free.and_then(|text| names.get(text)).or(node.value.as_ref()).cloned(),
        text: node.text.clone(),
        item: node.item.clone(),
        binding: node.binding.map(String::from),
        literal: node.literal.map(String::from),
        commutes: None,
        start: node.start.map(i64::from),
        end: node.end.map(i64::from),
    };
    let children = node.children.iter().map(|child| from_unit_with(child, names));
    assemble(raw, children.collect())
}

pub fn text(value: Option<String>) -> Option<Text> {
    value.map(Text::from)
}

const PROTOTYPE_NAMES: [&str; 12] = [
    "constructor",
    "__defineGetter__",
    "__defineSetter__",
    "hasOwnProperty",
    "__lookupGetter__",
    "__lookupSetter__",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toString",
    "valueOf",
    "__proto__",
    "toLocaleString",
];

pub fn normalized(mut raw: RawNode) -> Tree {
    let children = std::mem::take(&mut raw.children).into_iter().map(normalized).collect();
    assemble(raw, children)
}

fn assemble(raw: RawNode, children: Vec<Tree>) -> Tree {
    assert!(
        !PROTOTYPE_NAMES.contains(&raw.kind.as_str()),
        "near-duplicate tree: {} is not a node kind",
        raw.kind
    );
    if let Some(count) = arity(&raw.kind) {
        let valued_break = raw.kind == "break" && children.len() == 1;
        assert!(
            children.len() == count || valued_break,
            "near-duplicate tree: {} needs {count} children",
            raw.kind
        );
    }
    for slot in block_slots(&raw.kind) {
        assert!(
            &*children[*slot].kind == "block",
            "near-duplicate tree: child {slot} of {} must be a block",
            raw.kind
        );
    }
    if raw.kind == "name" {
        assert!(
            matches!(raw.binding.as_deref(), Some("bound" | "free")),
            "near-duplicate tree: a name needs binding"
        );
    }
    Arc::new(Node {
        kind: raw.kind.into(),
        children,
        value: text(raw.value),
        text: text(raw.text),
        item: text(raw.item),
        binding: text(raw.binding),
        literal: text(raw.literal),
        commutes: raw.commutes,
        start: raw.start,
        end: raw.end,
    })
}

impl Node {
    pub fn is(&self, kind: &str) -> bool {
        &*self.kind == kind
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
        self.is("name") && self.binding.as_deref() == Some("bound")
    }

    pub fn category(&self) -> &'static str {
        if STATEMENTS.contains(&&*self.kind) {
            "statement"
        } else if EXPRESSIONS.contains(&&*self.kind) {
            "expression"
        } else if self.is("type") {
            "type"
        } else {
            "structure"
        }
    }

    pub fn is_jump(&self) -> bool {
        matches!(&*self.kind, "return" | "throw" | "break" | "continue")
    }
}

pub fn is_jump(node: Option<&Tree>) -> bool {
    node.is_some_and(|node| node.is_jump())
}

pub fn make(kind: &str, children: Vec<Tree>) -> Node {
    Node {
        kind: kind.into(),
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
    json_text(out, Some(&node.kind));
    out.push_str(",\"children\":[");
    for (index, child) in node.children.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        write_json(out, child);
    }
    out.push(']');
    for (name, field) in [
        ("value", &node.value),
        ("text", &node.text),
        ("item", &node.item),
        ("binding", &node.binding),
        ("literal", &node.literal),
    ] {
        if let Some(field) = field {
            write!(out, ",\"{name}\":").expect("write");
            json_text(out, Some(field));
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
