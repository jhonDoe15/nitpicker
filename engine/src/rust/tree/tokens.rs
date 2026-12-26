//! The tokens of a macro's token tree at their places in the file, split at top-level separators,
//! and runs of them re-read as one Rust expression or pattern, so the shapes of `shapes` are built
//! from ordinary tree-sitter nodes.
use super::{Builder, DROPPED, PREFIX, SUFFIX};
use tree_sitter::Node as TsNode;

/// A run of tokens is read as a pattern as the pattern of the only arm of a `match`.
const PATTERN: (&str, &str) = ("fn __np() { match () { ", " => {} } }");

/// A token of a token tree with its bytes in the file; a nested `(..)`, `[..]` or `{..}` group is
/// one token.
#[derive(Clone, Copy)]
pub(super) struct Tok<'t, 's> {
    pub node: TsNode<'t>,
    pub text: &'s str,
    pub start: usize,
    pub end: usize,
}

impl Tok<'_, '_> {
    /// How far the token's tree lies from the file, to read the tokens of a nested group.
    pub fn shift(&self) -> isize {
        self.start as isize - self.node.start_byte() as isize
    }
}

/// The bytes a run of tokens covers, if it has any.
pub(super) fn span(run: &[Tok]) -> Option<(usize, usize)> {
    Some((run.first()?.start, run.last()?.end))
}

/// The runs of tokens between top-level separators `at`; a trailing one ends the last run.
/// None when a run between two separators is empty, which no macro means.
pub(super) fn split<'a, 't, 's>(run: &'a [Tok<'t, 's>], at: &str) -> Option<Runs<'a, 't, 's>> {
    let mut runs: Vec<&[Tok]> = run.split(|token| token.text == at).collect();
    if runs.last().is_some_and(|run| run.is_empty()) {
        runs.pop();
    }
    runs.iter().all(|run| !run.is_empty()).then_some(runs)
}

/// Whether a child of an array expression is one of its elements.
fn element(part: &TsNode) -> bool {
    part.is_named() && !DROPPED.contains(&part.kind())
}

/// Runs of tokens.
pub(super) type Runs<'a, 't, 's> = Vec<&'a [Tok<'t, 's>]>;

/// A run of macro text re-read as one expression, or as the `match_pattern` of a `match` arm.
pub struct Parsed {
    tree: tree_sitter::Tree,
    pub shift: isize,
    pattern: bool,
}

impl Parsed {
    /// The node the run reads as.
    pub fn node(&self) -> Option<TsNode<'_>> {
        if self.pattern {
            let arm = super::statement(&self.tree)?
                .child_by_field_name("body")?
                .named_child(0)?;
            let pattern = arm.child_by_field_name("pattern")?;
            pattern.child_by_field_name("condition").is_none().then_some(pattern)
        } else {
            let array = super::array_of(&self.tree)?;
            let parts = crate::engine::source::children(array);
            let repeat = parts.iter().any(|part| part.kind() == ";");
            let mut elements = parts.iter().filter(|part| element(part));
            let element = elements.next()?;
            (elements.next().is_none() && !repeat).then_some(*element)
        }
    }

    /// Whether the run is a string literal, as a format string is.
    pub fn is_string(&self) -> bool {
        let kind = self.node().map(|node| node.kind());
        matches!(kind, Some("string_literal" | "raw_string_literal"))
    }
}

impl<'s> Builder<'s> {
    /// The tokens between the delimiters of a token tree whose bytes lie `shift` from the file's,
    /// comments left out.
    pub(super) fn tokens<'t>(&self, tree: TsNode<'t>, shift: isize) -> Vec<Tok<'t, 's>> {
        let text: &'s str = self.text;
        let mut inner = crate::engine::source::children(tree);
        inner.pop();
        let at = |byte: usize| (byte as isize + shift).max(0) as usize;
        let mut tokens = Vec::new();
        for node in inner.into_iter().skip(1).filter(|node| !DROPPED.contains(&node.kind())) {
            let (start, end) = (at(node.start_byte()), at(node.end_byte()));
            tokens.push(Tok {
                node,
                text: text.get(start..end).unwrap_or_default(),
                start,
                end,
            });
        }
        tokens
    }

    /// A run of tokens read as one expression, or as one pattern when `pattern`.
    pub(super) fn parse(&self, run: &[Tok], pattern: bool) -> Option<Parsed> {
        let (start, end) = span(run)?;
        let wrap = if pattern { PATTERN } else { (PREFIX, SUFFIX) };
        let (tree, shift) = super::reparse(self.text, start, end, wrap)?;
        let parsed = Parsed { tree, shift, pattern };
        parsed.node()?;
        Some(parsed)
    }
}
