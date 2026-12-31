use super::{Id, Token};
use crate::engine::source::SourceFile;
use crate::java::annotations_run::run_from;
use std::cell::{Cell, RefCell};
use tree_sitter::Node;

/// A token before the tree is laid out. One without a span takes its position from its first child, else from the
/// token after it.
pub struct Draft {
    pub kind: &'static str,
    span: Option<(usize, usize)>,
    pub kids: Vec<Draft>,
}

pub fn group(kind: &'static str, kids: Vec<Draft>) -> Draft {
    Draft { kind, span: None, kids }
}

pub fn leaf(kind: &'static str, node: Node) -> Draft {
    token(kind, node, Vec::new())
}

pub fn token(kind: &'static str, node: Node, kids: Vec<Draft>) -> Draft {
    spanning(kind, (node.start_byte(), node.end_byte()), kids)
}

pub fn spanning(kind: &'static str, span: (usize, usize), kids: Vec<Draft>) -> Draft {
    Draft {
        kind,
        span: Some(span),
        kids,
    }
}

pub struct Builder<'f> {
    pub file: &'f SourceFile,
    unknown: Cell<bool>,
    left_out: RefCell<Vec<(usize, usize)>>,
}

impl<'f> Builder<'f> {
    /// Notes a construct the tree has no shape for; the file then has no tree.
    pub fn unknown(&self) -> Vec<Draft> {
        self.unknown.set(true);
        Vec::new()
    }

    /// Notes the annotations from an offset on as code the tree has no tokens for.
    pub fn leave_out(&self, from: usize) {
        let written = run_from(&self.file.text, from).0;
        self.left_out
            .borrow_mut()
            .extend(written.iter().map(|annotation| (annotation.start, annotation.end)));
    }

    pub fn text(&self, node: Node) -> &'f str {
        &self.file.text[node.byte_range()]
    }
}

pub fn is_comment(node: &Node) -> bool {
    matches!(node.kind(), "line_comment" | "block_comment")
}

/// The children of a node, tokens included and comments left out.
pub fn kids<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut cursor = node.walk();
    node.children(&mut cursor).filter(|child| !is_comment(child)).collect()
}

pub fn named<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    kids(node).into_iter().find(|child| child.kind() == kind)
}

pub fn is_annotation(node: &Node) -> bool {
    matches!(node.kind(), "annotation" | "marker_annotation")
}

pub fn tokens(file: &SourceFile) -> Option<Vec<Token>> {
    let builder = Builder {
        file,
        unknown: Cell::new(false),
        left_out: RefCell::default(),
    };
    let root = builder.unit(file.tree.root_node());
    if builder.unknown.get() {
        return None;
    }
    let mut out = Vec::new();
    lay_out(root, None, 0, file.text.len(), &mut out);
    is_whole(file, &out, &builder.left_out.take()).then_some(out)
}

fn start_of(draft: &Draft, next: usize) -> usize {
    match draft.span {
        Some((start, _)) => start,
        None => draft.kids.first().map_or(next, |first| {
            let after = draft.kids.get(1..).map_or(next, |rest| starts(rest, next));
            start_of(first, after)
        }),
    }
}

fn starts(drafts: &[Draft], next: usize) -> usize {
    drafts
        .first()
        .map_or(next, |first| start_of(first, starts(&drafts[1..], next)))
}

fn lay_out(draft: Draft, parent: Option<Id>, place: usize, next: usize, out: &mut Vec<Token>) -> Id {
    let start = start_of(&draft, next);
    let end = draft.span.map_or(start, |(_, end)| end);
    let id = out.len();
    out.push(Token {
        kind: draft.kind,
        start,
        end,
        parent,
        children: Vec::new(),
        place,
    });
    let mut after = Vec::with_capacity(draft.kids.len());
    let mut following = next;
    for kid in draft.kids.iter().rev() {
        after.push(following);
        following = start_of(kid, following);
    }
    let children = draft
        .kids
        .into_iter()
        .zip(after.into_iter().rev())
        .enumerate()
        .map(|(place, (kid, next))| lay_out(kid, Some(id), place, next, out))
        .collect();
    out[id].children = children;
    id
}

/// Whether the tokens hold all the code of the file: the parser reads some constructs from changed text.
fn is_whole(file: &SourceFile, tokens: &[Token], left_out: &[(usize, usize)]) -> bool {
    let mut covered = vec![false; file.text.len()];
    for token in tokens {
        covered[token.start..token.end].fill(true);
    }
    for (start, end) in left_out {
        covered[*start..*end].fill(true);
    }
    crate::engine::source::walk(file.tree.root_node(), |node| {
        if is_comment(&node) {
            covered[node.byte_range()].fill(true);
        }
    });
    let is_blank = |byte: u8| byte.is_ascii_whitespace() || byte == 0x0b || byte == 0x1a;
    file.text
        .bytes()
        .zip(covered)
        .all(|(byte, covered)| covered || is_blank(byte))
}
