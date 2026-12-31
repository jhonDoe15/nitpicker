//! palantir-java-format's choice of breaks. A level that does not fit on its line can be laid out in several ways; they
//! are tried from the same state, and mostly the one with fewer lines stays.
mod inline;
mod levels;
mod opening;
mod slots;

use super::layout::{Doc, Layout};
pub use opening::{AsLast, Manner, Opening};
use slots::Slots;

#[derive(Clone, Copy, Debug)]
struct State {
    last_indent: i32,
    indent: i32,
    column: usize,
    must_break: bool,
    lines: usize,
}

impl State {
    /// The state behind a level: only the place in the text comes from inside of it.
    fn after(self, inner: State) -> State {
        State {
            column: inner.column,
            lines: inner.lines,
            ..self
        }
    }

    fn without_indent(self) -> State {
        State {
            indent: self.last_indent,
            must_break: false,
            ..self
        }
    }
}

/// How a level starts when the empty levels in it are left out.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Start {
    Empty,
    Break,
    Text,
}

/// The levels that are laid out for a file, tries included, before it is given up: each level that has two ways doubles
/// the work for the levels in it. No real file seen needs a tenth of it.
const MOST_LEVELS: usize = 3_000_000;

struct Explorer<'l, 'i, 't> {
    layout: &'l Layout<'i, 't>,
    starts: Vec<Start>,
    /// The most levels with a break that lie in each other.
    depths: Vec<usize>,
    slots: Slots,
    levels_left: usize,
}

impl<'l, 'i, 't> Explorer<'l, 'i, 't> {
    fn new(layout: &'l Layout<'i, 't>) -> Self {
        let count = layout.docs.len();
        let mut explorer = Explorer {
            layout,
            starts: vec![Start::Text; count],
            depths: vec![0; count],
            slots: Slots::new(count, layout.taken.len()),
            levels_left: MOST_LEVELS,
        };
        for at in (0..count).rev() {
            match &layout.docs[at] {
                Doc::Break { .. } => explorer.starts[at] = Start::Break,
                Doc::Level { docs, .. } => explorer.judge(at, docs),
                _ => {}
            }
        }
        explorer
    }

    fn judge(&mut self, level: usize, docs: &[usize]) {
        let starts = docs.iter().map(|doc| self.starts[*doc]);
        self.starts[level] = starts
            .into_iter()
            .find(|start| *start != Start::Empty)
            .unwrap_or(Start::Empty);
        let inner = docs.iter().map(|doc| self.depths[*doc]).max().unwrap_or(0);
        let has_break = docs.iter().any(|doc| self.is_break(*doc));
        self.depths[level] = inner + usize::from(has_break);
    }

    fn is_break(&self, doc: usize) -> bool {
        matches!(self.layout.docs[doc], Doc::Break { .. })
    }

    /// The level at a place, with what is in it.
    fn level(&self, doc: usize) -> Option<(Opening, &'l [usize])> {
        match &self.layout.docs[doc] {
            Doc::Level { opening, docs, .. } => Some((*opening, docs)),
            _ => None,
        }
    }

    fn width(&self, docs: &[usize]) -> usize {
        self.layout.width_of(docs)
    }
}

impl Layout<'_, '_> {
    /// Nothing when the levels of the file lie too deep in each other to try all ways.
    pub fn explore(&mut self) -> Option<()> {
        let mut explorer = Explorer::new(self);
        explorer.compute(
            0,
            State {
                last_indent: 0,
                indent: 0,
                column: 0,
                must_break: false,
                lines: 0,
            },
        );
        if explorer.levels_left == 0 {
            return None;
        }
        let Slots {
            one_line,
            broken,
            texts,
            taken,
            ..
        } = explorer.slots;
        self.taken = taken;
        for (at, text) in texts.into_iter().enumerate() {
            self.settle(at, one_line[at], broken[at], text);
        }
        Some(())
    }
}
