//! The tree every Rust rule reads, built-in and custom: tree-sitter-rust's named nodes without comments and empty
//! statements, kept in document order with their parents, children and fields. The arguments of a macro called with
//! `(..)` or `[..]` are read as expressions when they parse as a list of them (`format!("{}", x)`, `vec![0; n]`), at
//! their offsets in the file; other macro arguments stay tokens, and nothing inside a `macro_rules!` definition is kept.
//! Macros whose arguments are not an expression list get their own shape (see `shapes`): the
//! branches of `select!`, the fields of `tracing` macros and `#[instrument(..)]`, and the `{name}`
//! captures of format strings (see `format`).
mod format;
mod select;
mod shapes;
mod tokens;

use crate::engine::source::SourceFile;
pub use select::{Arm, select_arms};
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
    /// Whether some child stands in a field; a list of items or statements may hold thousands of children and none.
    fields: bool,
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
static GRAMMAR: std::sync::LazyLock<tree_sitter::Language> =
    std::sync::LazyLock::new(|| tree_sitter_rust::LANGUAGE.into());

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
    if text.get(start + 1..end - 1)?.trim().is_empty() {
        return None;
    }
    reparse(text, start + 1, end - 1, (PREFIX, SUFFIX))
}

/// Bytes `start..end` of a file read as Rust between the two halves of `wrap`, if that reads
/// without errors: the tree and how far the snippet's offsets lie from the file's.
fn reparse(text: &str, start: usize, end: usize, wrap: (&str, &str)) -> Option<Reparsed> {
    let (prefix, suffix) = wrap;
    let inner = text.get(start..end)?;
    let snippet = format!("{prefix}{inner}{suffix}");
    let tree = crate::engine::runner::parse_text(&snippet, &super::Rust)?;
    (!tree.root_node().has_error()).then_some((tree, start as isize - prefix.len() as isize))
}

/// The first statement of the function a snippet wraps, as its expression.
fn statement(tree: &tree_sitter::Tree) -> Option<TsNode<'_>> {
    let function = tree.root_node().named_child(0)?;
    let statement = function.child_by_field_name("body")?.named_child(0)?;
    let wrapped = statement.kind() == "expression_statement";
    if wrapped {
        statement.named_child(0)
    } else {
        Some(statement)
    }
}

/// The array expression of a tree `macro_arguments` gave.
pub fn array_of(tree: &tree_sitter::Tree) -> Option<TsNode<'_>> {
    statement(tree).filter(|array| array.kind() == "array_expression")
}

/// The field of a node, as tree-sitter names it.
type Field = Option<&'static str>;

/// The field and the parent of a node.
type Place = (Field, u32);

/// A snippet's tree with how far its offsets lie from the file's.
type Reparsed = (tree_sitter::Tree, isize);

struct Builder<'s> {
    text: &'s str,
    nodes: Vec<Node>,
    last: Vec<u32>,
    /// The named arguments of the macro whose format string is being visited: set only then, so
    /// its text gets the `{name}` captures that are not one of them.
    format: Option<Vec<String>>,
}

impl Builder<'_> {
    /// A node over bytes `span` of the file, below `parent`, with no children yet.
    fn push(&mut self, kind: &'static str, field: Field, span: (usize, usize), parent: u32) -> u32 {
        let id = self.nodes.len() as u32;
        let (start, end) = span;
        let children = Vec::new();
        self.nodes.push(Node {
            kind,
            field,
            start,
            end,
            parent,
            children,
            fields: false,
            marks: String::new(),
        });
        self.last.push(id);
        if parent != ROOT {
            let outer = &mut self.nodes[parent as usize];
            outer.children.push(id);
            outer.fields |= field.is_some();
        }
        id
    }

    fn add(&mut self, node: TsNode, field: Option<&'static str>, parent: u32, shift: isize) -> u32 {
        let at = |byte: usize| (byte as isize + shift).max(0) as usize;
        self.push(kind(node), field, (at(node.start_byte()), at(node.end_byte())), parent)
    }

    /// Ends a node: everything added since it lies below it.
    fn close(&mut self, id: u32) {
        self.last[id as usize] = self.nodes.len() as u32 - 1;
    }

    fn visit(&mut self, node: TsNode, field: Option<&'static str>, parent: u32, shift: isize) {
        let id = self.add(node, field, parent, shift);
        if node.kind() == "macro_definition" {
            return;
        }
        if node.kind() == "string_content" && self.format.is_some() {
            self.captures(id);
        }
        let mut cursor = node.walk();
        let mut marks = Vec::new();
        if cursor.goto_first_child() {
            loop {
                let child = cursor.node();
                let field = cursor.field_id().and_then(|id| GRAMMAR.field_name_for_id(id.get()));
                let owns = matches!(node.kind(), "macro_invocation" | "attribute");
                if child.kind() == "token_tree" && owns {
                    self.arguments(node, child, (field, id), shift);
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
        self.close(id);
    }

    /// The token tree of a macro or an attribute (`owner`): in the shape its owner gives it, else,
    /// for a macro, the expressions its arguments read as when they do, else its tokens.
    fn arguments(&mut self, owner: TsNode, tokens: TsNode, place: Place, outer: isize) {
        if self.shaped(owner, tokens, place, outer) {
            return;
        }
        let (field, parent) = place;
        let at = |byte: usize| (byte as isize + outer).max(0) as usize;
        let (start, end) = (at(tokens.start_byte()), at(tokens.end_byte()));
        let call = owner.kind() == "macro_invocation";
        let read = call.then(|| macro_arguments(self.text, start, end)).flatten();
        let Some((tree, shift)) = read else {
            self.visit(tokens, field, parent, outer);
            return;
        };
        let Some(array) = array_of(&tree) else {
            self.visit(tokens, field, parent, outer);
            return;
        };
        let id = self.add(tokens, field, parent, outer);
        if crate::engine::source::children(array)
            .iter()
            .any(|child| child.kind() == ";")
        {
            self.nodes[id as usize].marks = "repeat".into();
        }
        let mut cursor = array.walk();
        for element in array
            .named_children(&mut cursor)
            .filter(|element| !DROPPED.contains(&element.kind()))
        {
            self.visit(element, None, id, shift);
        }
        self.close(id);
    }
}

impl RustTree {
    pub fn of(file: &SourceFile) -> RustTree {
        let (nodes, last) = (Vec::new(), Vec::new());
        let mut builder = Builder {
            text: &file.text,
            nodes,
            last,
            format: None,
        };
        builder.visit(file.tree.root_node(), None, ROOT, 0);
        let lines = std::iter::once(0)
            .chain(file.text.match_indices('\n').map(|(at, _)| at + 1))
            .collect();
        RustTree {
            nodes: builder.nodes,
            last: builder.last,
            lines,
        }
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
            let kept = last
                .as_ref()
                .filter(|kept| kept.parsed.shares_nodes(&file.tree) || kept.text == file.text);
            if let Some(kept) = kept {
                return kept.tree.clone();
            }
            let tree = Rc::new(RustTree::of(file));
            *last = Some(Kept {
                parsed: file.tree.clone(),
                text: file.text.clone(),
                tree: tree.clone(),
            });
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
        if !self.nodes[id as usize].fields {
            return None;
        }
        self.children(id)
            .iter()
            .copied()
            .find(|child| self.nodes[*child as usize].field == Some(name))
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

/// The tree built last, with the parse and the text it was built from. The parse is kept so that no other one takes its
/// place in memory and is mistaken for it; another parse of the same text shares the tree too.
struct Kept {
    parsed: tree_sitter::Tree,
    text: String,
    tree: Rc<RustTree>,
}

thread_local! {
    static LAST: RefCell<Option<Kept>> = const { RefCell::new(None) };
}
