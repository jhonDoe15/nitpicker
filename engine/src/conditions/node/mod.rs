//! The tree the condition rules read: the language-neutral tree of a unit, with what they learn about its values.
//! Nodes are told apart by where they are, as the rules ask about places and not about texts.
pub mod neutral;
pub mod raw;

use crate::typescript::rules::logic_terms::{NamedTest, ValueModel};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

pub type Text = Arc<str>;
pub type Tree = Arc<Node>;
pub type Names = FxHashSet<Text>;

/// The width of a whole number that wraps around.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Width {
    pub bits: u32,
    pub signed: bool,
}

#[derive(Clone, Default, Debug)]
pub struct Node {
    pub kind: &'static str,
    pub children: Vec<Tree>,
    pub value: Option<Text>,
    pub text: Option<Text>,
    pub item: Option<Text>,
    pub literal: Option<&'static str>,
    pub binding: Option<&'static str>,
    pub start: Option<i64>,
    pub end: Option<i64>,
    pub unstable: bool,
    pub address_taken: bool,
    pub width: Option<Width>,
    pub model: Option<ValueModel>,
    pub operation: Option<&'static str>,
    /// Set on the root of the test of a helper that stands for the call to it.
    pub helper: Option<Arc<NamedTest>>,
    pub via_helper: bool,
    /// Set on a `==` that compares values, never references.
    pub equal: bool,
}

impl Node {
    pub fn is(&self, kind: &str) -> bool {
        self.kind == kind
    }

    pub fn value_is(&self, value: &str) -> bool {
        self.value.as_deref() == Some(value)
    }

    pub fn value_in(&self, values: &[&str]) -> bool {
        self.value.as_deref().is_some_and(|value| values.contains(&value))
    }

    pub fn is_statement(&self, value: &str) -> bool {
        self.is("statement") && self.value_is(value)
    }

    pub fn is_literal(&self, literal: &str) -> bool {
        self.is("literal") && self.literal == Some(literal)
    }

    /// The child the shape of the tree guarantees.
    pub fn child(&self, index: usize) -> &Tree {
        self.children
            .get(index)
            .expect("condition tree: a node the tree shape guarantees is missing")
    }

    pub fn first(&self) -> &Tree {
        self.child(0)
    }

    pub fn is_name(&self, binding: &str) -> bool {
        self.is("name") && self.binding == Some(binding)
    }

    pub fn is_bound(&self) -> bool {
        self.is_name("bound")
    }

    pub fn is_chain(&self) -> bool {
        self.is("binary") && self.value_in(&["&&", "||"])
    }

    pub fn with(&self, children: Vec<Tree>) -> Node {
        Node {
            children,
            ..self.clone()
        }
    }

    pub fn or_text<'n>(&'n self, other: &'n str) -> &'n str {
        self.text.as_deref().unwrap_or(other)
    }

    /// The source of the node, as a message shows it.
    pub fn source(&self) -> &str {
        self.text.as_deref().or(self.value.as_deref()).unwrap_or("")
    }

    /// The source of the node, or where to find it when it has none.
    pub fn shown(&self) -> String {
        self.shown_as("condition")
    }

    pub fn shown_as(&self, subject: &str) -> String {
        match &self.text {
            Some(text) => text.to_string(),
            None => format!("the {subject} on line {}", self.line()),
        }
    }

    pub fn line(&self) -> String {
        self.start
            .map_or_else(|| "undefined".to_string(), |line| line.to_string())
    }
}

/// Text that JavaScript writes as `undefined` where there is none.
pub fn written(text: Option<&Text>) -> &str {
    text.map_or("undefined", |text| text)
}

pub fn literal(literal: &'static str, value: &str) -> Node {
    Node {
        kind: "literal",
        literal: Some(literal),
        value: Some(value.into()),
        ..Node::default()
    }
}

/// A comparison or a chain of two nodes that the source does not hold as such.
pub fn binary(operator: &str, left: &Tree, right: &Tree) -> Node {
    Node {
        kind: "binary",
        value: Some(operator.into()),
        text: Some(format!("{} {operator} {}", left.source(), right.source()).into()),
        start: left.start,
        end: right.end.or(left.end),
        children: vec![left.clone(), right.clone()],
        ..Node::default()
    }
}

pub fn value_equal(left: &Tree, right: &Tree) -> Tree {
    Arc::new(Node {
        equal: true,
        ..binary("==", left, right)
    })
}

/// Visits the node and all below it, each before what it holds.
pub fn each<'n>(node: &'n Tree, visit: &mut impl FnMut(&'n Tree)) {
    visit(node);
    for child in &node.children {
        each(child, visit);
    }
}

pub fn any(node: &Tree, test: &impl Fn(&Tree) -> bool) -> bool {
    test(node) || node.children.iter().any(|child| any(child, test))
}

/// The tree with every node built again after its children. A node that sits in two places on one level stays one
/// node, and one on two levels becomes two, so that a condition a helper tests twice is reported for each place.
pub fn rebuilt(node: &Tree, build: &mut impl FnMut(&Tree, Vec<Tree>) -> Tree) -> Tree {
    rebuilt_at(0, node, build, &mut FxHashMap::default())
}

fn rebuilt_at(
    depth: usize,
    node: &Tree,
    build: &mut impl FnMut(&Tree, Vec<Tree>) -> Tree,
    shared: &mut FxHashMap<(usize, usize), Tree>,
) -> Tree {
    let is_shared = Arc::strong_count(node) > 1;
    let key = (depth, place(node));
    if is_shared && let Some(built) = shared.get(&key) {
        return built.clone();
    }
    let children = node
        .children
        .iter()
        .map(|child| rebuilt_at(depth + 1, child, build, shared))
        .collect();
    let built = build(node, children);
    if is_shared {
        shared.insert(key, built.clone());
    }
    built
}

fn place(node: &Tree) -> usize {
    Arc::as_ptr(node) as usize
}

pub fn same(left: &Tree, right: &Tree) -> bool {
    Arc::ptr_eq(left, right)
}

/// Values by node. The map keeps its nodes, so that no later node takes the place of one it knows.
pub struct NodeMap<Value>(FxHashMap<usize, (Tree, Value)>);

impl<Value> Default for NodeMap<Value> {
    fn default() -> Self {
        NodeMap(FxHashMap::default())
    }
}

impl<Value> NodeMap<Value> {
    pub fn get(&self, node: &Tree) -> Option<&Value> {
        self.0.get(&place(node)).map(|(_, value)| value)
    }

    pub fn has(&self, node: &Tree) -> bool {
        self.0.contains_key(&place(node))
    }

    /// Whether the node was new.
    pub fn insert(&mut self, node: &Tree, value: Value) -> bool {
        self.0.insert(place(node), (node.clone(), value)).is_none()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }
}
