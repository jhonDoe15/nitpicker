//! The tree every Rust rule reads, built-in and custom: tree-sitter-rust's named nodes without comments and empty
//! statements, kept in document order with their parents, children and fields. The arguments of a macro called with
//! `(..)` or `[..]` are read as expressions when they parse as a list of them (`format!("{}", x)`, `vec![0; n]`), at
//! their offsets in the file; other macro arguments stay tokens, and nothing inside a `macro_rules!` definition is kept.
use crate::engine::source::SourceFile;
use std::cell::RefCell;
use std::rc::Rc;
use tree_sitter::Node as TsNode;

pub const ROOT: u32 = u32::MAX;

pub struct Node {
    pub kind: &'static str,
    pub field: Option<&'static str>,
    pub start: usize,
    pub end: usize,
    pub parent: u32,
    pub children: Vec<u32>,
    /// The anonymous tokens of the node that say what it does: operators and keywords, punctuation left out.
    pub marks: String,
}

pub struct RustTree {
    pub nodes: Vec<Node>,
    /// The last node below each node, so a node's descendants are `id + 1..=last[id]`.
    pub last: Vec<u32>,
    lines: Vec<usize>,
}

const PUNCTUATION: &[&str] = &["(", ")", "[", "]", "{", "}", ",", ";", "->", ":", "=>"];
const DROPPED: &[&str] = &["line_comment", "block_comment", "empty_statement"];
static GRAMMAR: std::sync::LazyLock<tree_sitter::Language> = std::sync::LazyLock::new(|| tree_sitter_rust::LANGUAGE.into());

/// The kind of a node, kept as long as the grammar is.
pub fn kind(node: TsNode) -> &'static str {
    GRAMMAR.node_kind_for_id(node.kind_id()).unwrap_or_default()
}

const PREFIX: &str = "fn __np() { [";
const SUFFIX: &str = "]; }";

/// The arguments of a macro call, whose token tree spans `start..end` of the file, as the elements of an array
/// expression, if they read as one: its tree and how far the snippet's offsets lie from the file's.
pub fn macro_arguments(text: &str, start: usize, end: usize) -> Option<(tree_sitter::Tree, isize)> {
    let open = text.get(start..start + 1)?;
    if !matches!(open, "(" | "[") || end < start + 2 {
        return None;
    }
    let inner = text.get(start + 1..end - 1)?;
    if inner.trim().is_empty() {
        return None;
    }
    let tree = crate::engine::runner::parse_text(&format!("{PREFIX}{inner}{SUFFIX}"), &super::Rust)?;
    if tree.root_node().has_error() {
        return None;
    }
    Some((tree, (start + 1) as isize - PREFIX.len() as isize))
}

/// The array expression of a tree `macro_arguments` gave.
pub fn array_of(tree: &tree_sitter::Tree) -> Option<TsNode<'_>> {
    let function = tree.root_node().named_child(0)?;
    let body = function.child_by_field_name("body")?;
    let statement = body.named_child(0)?;
    let array = if statement.kind() == "expression_statement" { statement.named_child(0)? } else { statement };
    (array.kind() == "array_expression").then_some(array)
}

struct Builder<'s> {
    text: &'s str,
    nodes: Vec<Node>,
    last: Vec<u32>,
}

impl Builder<'_> {
    fn add(&mut self, node: TsNode, field: Option<&'static str>, parent: u32, shift: isize) -> u32 {
        let id = self.nodes.len() as u32;
        let at = |byte: usize| (byte as isize + shift).max(0) as usize;
        self.nodes.push(Node { kind: kind(node), field, start: at(node.start_byte()), end: at(node.end_byte()), parent, children: Vec::new(), marks: String::new() });
        self.last.push(id);
        if parent != ROOT {
            self.nodes[parent as usize].children.push(id);
        }
        id
    }

    fn visit(&mut self, node: TsNode, field: Option<&'static str>, parent: u32, shift: isize) {
        let id = self.add(node, field, parent, shift);
        if node.kind() == "macro_definition" {
            return;
        }
        let mut cursor = node.walk();
        let mut marks = Vec::new();
        if cursor.goto_first_child() {
            loop {
                let child = cursor.node();
                let field = cursor.field_id().and_then(|id| GRAMMAR.field_name_for_id(id.get()));
                if child.kind() == "token_tree" && node.kind() == "macro_invocation" {
                    self.arguments(child, field, id, shift);
                } else if child.is_named() && !DROPPED.contains(&child.kind()) {
                    self.visit(child, field, id, shift);
                } else if !child.is_named() && !PUNCTUATION.contains(&child.kind()) {
                    marks.push(kind(child));
                }
                if !cursor.goto_next_sibling() {
                    break;
                }
            }
        }
        self.nodes[id as usize].marks = marks.join(" ");
        self.last[id as usize] = self.nodes.len() as u32 - 1;
    }

    /// A macro's token tree, holding the expressions its arguments read as when they do.
    fn arguments(&mut self, tokens: TsNode, field: Option<&'static str>, parent: u32, outer: isize) {
        let at = |byte: usize| (byte as isize + outer).max(0) as usize;
        let Some((tree, shift)) = macro_arguments(self.text, at(tokens.start_byte()), at(tokens.end_byte())) else {
            self.visit(tokens, field, parent, outer);
            return;
        };
        let Some(array) = array_of(&tree) else {
            self.visit(tokens, field, parent, outer);
            return;
        };
        let id = self.add(tokens, field, parent, outer);
        if crate::engine::source::children(array).iter().any(|child| child.kind() == ";") {
            self.nodes[id as usize].marks = "repeat".into();
        }
        let mut cursor = array.walk();
        for element in array.named_children(&mut cursor).filter(|element| !DROPPED.contains(&element.kind())) {
            self.visit(element, None, id, shift);
        }
        self.last[id as usize] = self.nodes.len() as u32 - 1;
    }
}

impl RustTree {
    pub fn of(file: &SourceFile) -> RustTree {
        let mut builder = Builder { text: &file.text, nodes: Vec::new(), last: Vec::new() };
        builder.visit(file.tree.root_node(), None, ROOT, 0);
        let lines = std::iter::once(0).chain(file.text.match_indices('\n').map(|(at, _)| at + 1)).collect();
        RustTree { nodes: builder.nodes, last: builder.last, lines }
    }

    /// Line and column, both from 1, of a byte offset; the column counts UTF-16 units, as findings give them.
    pub fn place(&self, text: &str, byte: usize) -> (usize, usize) {
        let line = self.lines.partition_point(|start| *start <= byte);
        let before = text.get(self.lines[line - 1]..byte).unwrap_or_default();
        (line, before.encode_utf16().count() + 1)
    }

    pub fn source<'t>(&self, text: &'t str, id: u32) -> &'t str {
        let node = &self.nodes[id as usize];
        text.get(node.start..node.end.max(node.start)).unwrap_or_default()
    }

    /// The tree of a file, built once for every rule that checks it: the runner checks one file at a time on a
    /// thread, so the built-in rules and the custom ones reuse the tree the first of them built.
    pub fn shared(file: &SourceFile) -> Rc<RustTree> {
        LAST.with(|last| {
            let mut last = last.borrow_mut();
            if let Some((_, tree)) = last.as_ref().filter(|(text, _)| *text == file.text) {
                return tree.clone();
            }
            let tree = Rc::new(RustTree::of(file));
            *last = Some((file.text.clone(), tree.clone()));
            tree
        })
    }

    pub fn kind(&self, id: u32) -> &'static str {
        self.nodes[id as usize].kind
    }

    pub fn parent(&self, id: u32) -> Option<u32> {
        let parent = self.nodes[id as usize].parent;
        (parent != ROOT).then_some(parent)
    }

    pub fn children(&self, id: u32) -> &[u32] {
        &self.nodes[id as usize].children
    }

    /// The first child in the field `name`, as tree-sitter's `child_by_field_name` gives it.
    pub fn field(&self, id: u32, name: &str) -> Option<u32> {
        self.children(id).iter().copied().find(|child| self.nodes[*child as usize].field == Some(name))
    }

    /// The operator or keyword tokens of a node: the `==` of a comparison, the `+=` of a compound assignment.
    pub fn marks(&self, id: u32) -> &str {
        &self.nodes[id as usize].marks
    }

    /// A node and everything below it, in document order.
    pub fn below(&self, id: u32) -> std::ops::RangeInclusive<u32> {
        id..=self.last[id as usize]
    }
}

thread_local! {
    /// The text of the file whose tree was built last on this thread, with that tree.
    static LAST: RefCell<Option<(String, Rc<RustTree>)>> = const { RefCell::new(None) };
}
