//! The Indentation check of Checkstyle, written from its documentation and from what it reports. It follows the
//! syntax tree down and knows for each construct the columns its lines may start at.
mod calls;
mod declarations;
mod expressions;
mod levels;
mod statements;

use super::layout::Width;
use super::report::{Report, expanded};
use super::tree::{Id, Tree};
pub use levels::Levels;
use std::cell::RefCell;
use std::collections::BTreeMap;

const SOURCE: &str = "com.puppycrawl.tools.checkstyle.checks.indentation.IndentationCheck";

/// How far a continued line stands from the line it continues.
const WRAP: usize = 4;

pub struct Steps {
    pub basic: usize,
    pub brace: usize,
    pub case: usize,
    pub throws: usize,
    pub array: usize,
}

impl Steps {
    fn of(width: Width) -> Self {
        match width {
            Width::Two => Steps {
                basic: 2,
                brace: 2,
                case: 2,
                throws: 4,
                array: 2,
            },
            Width::Four => Steps {
                basic: 4,
                brace: 0,
                case: 4,
                throws: 4,
                array: 8,
            },
        }
    }
}

pub struct Indentation<'t, 'f> {
    tree: &'t Tree<'f>,
    steps: Steps,
    /// The byte offset each line starts at.
    starts: Vec<usize>,
    /// For each token, the offsets where the code under it starts and ends.
    extents: Vec<(usize, usize)>,
    /// The token that each line of code starts with, by offset.
    leaders: Vec<Option<Id>>,
    /// The message for each line, by 0-based line: a line is reported once.
    found: RefCell<BTreeMap<usize, (usize, String)>>,
}

pub fn check(tree: &Tree, width: Width, report: &mut Report) {
    let starts: Vec<usize> = std::iter::once(0)
        .chain(tree.text.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    let mut check = Indentation {
        extents: extents(tree),
        leaders: vec![None; starts.len()],
        found: RefCell::default(),
        steps: Steps::of(width),
        starts,
        tree,
    };
    check.find_leaders();
    if let Some(unit) = tree.ids().next() {
        check.unit(unit);
    }
    for (line, (column, message)) in check.found.take() {
        // nitpicker's configuration leaves out the lines that the end of a text block starts.
        let ends_text =
            |id: &Id| tree.kind(*id) == "TEXT_BLOCK_LITERAL_END" && check.column(tree.token(*id).start) + 1 == column;
        if check.leaders[line].is_some_and(|leader| ends_text(&leader)) {
            continue;
        }
        report.push(line + 1, column, SOURCE, message);
    }
}

fn extents(tree: &Tree) -> Vec<(usize, usize)> {
    let mut extents: Vec<(usize, usize)> = tree
        .ids()
        .map(|id| (tree.token(id).start, tree.token(id).end))
        .collect();
    for id in tree.ids().rev() {
        if let Some(parent) = tree.parent(id) {
            let (start, end) = extents[id];
            extents[parent] = (extents[parent].0.min(start), extents[parent].1.max(end));
        }
    }
    extents
}

impl<'f> Indentation<'_, 'f> {
    fn find_leaders(&mut self) {
        for id in self.tree.ids() {
            let token = self.tree.token(id);
            if token.end == token.start {
                continue;
            }
            let line = self.line(token.start);
            let is_first = self.leaders[line].is_none_or(|leader| self.tree.token(leader).start > token.start);
            if is_first {
                self.leaders[line] = Some(id);
            }
        }
    }

    /// The 0-based line of an offset.
    fn line(&self, at: usize) -> usize {
        self.starts.partition_point(|start| *start <= at) - 1
    }

    fn line_of(&self, id: Id) -> usize {
        self.line(self.tree.token(id).start)
    }

    fn column(&self, at: usize) -> usize {
        let line = self.line(at);
        let start = self.starts[line];
        let end = self.starts.get(line + 1).map_or(self.tree.text.len(), |next| next - 1);
        expanded(
            &self.tree.text[start..end],
            self.tree.text[start..at].encode_utf16().count(),
        )
    }

    fn column_of(&self, id: Id) -> usize {
        self.column(self.tree.token(id).start)
    }

    fn indent_at(&self, line: usize) -> usize {
        let text = &self.tree.text[self.starts[line]..];
        self.column(self.starts[line] + text.len() - text.trim_start_matches([' ', '\t', '\u{c}']).len())
    }

    /// The column that the line of a token starts at.
    fn line_indent(&self, id: Id) -> usize {
        self.indent_at(self.line_of(id))
    }

    /// The offset where the code under a token starts.
    fn start(&self, id: Id) -> usize {
        self.extents[id].0
    }

    fn start_line(&self, id: Id) -> usize {
        self.line(self.start(id))
    }

    fn is_line_start(&self, at: usize) -> bool {
        self.tree.text[self.starts[self.line(at)]..at]
            .chars()
            .all(|c| matches!(c, ' ' | '\t' | '\u{c}'))
    }

    /// The indentation of the line of an offset that no code stands before; a comment may stand before it.
    fn opens(&self, at: usize) -> Option<usize> {
        let line = self.line(at);
        let is_first = self.leaders[line].is_some_and(|leader| self.tree.token(leader).start == at);
        is_first.then(|| self.indent_at(line))
    }

    /// The code that no other code stands before on its line stands at one of the levels.
    fn opening(&self, at: usize, name: &str, levels: &Levels) {
        if let Some(column) = self.opens(at).filter(|column| !levels.accepts(*column)) {
            self.report(at, column, &format!("'{name}' child"), levels);
        }
    }

    fn leads(&self, id: Id) -> bool {
        self.is_line_start(self.tree.token(id).start)
    }

    fn note(&self, at: usize, subject: &str, is_child: bool, levels: &Levels) {
        let subject = if is_child {
            format!("'{subject}' child")
        } else {
            format!("'{subject}'")
        };
        self.report(at, self.column(at), &subject, levels);
    }

    /// Reports a line, at the column of an offset in it, for code that starts at a column.
    fn report(&self, at: usize, column: usize, subject: &str, levels: &Levels) {
        let message = format!("{subject} has incorrect indentation level {column}, expected level should be {levels}.");
        self.found
            .borrow_mut()
            .entry(self.line(at))
            .or_insert((self.column(at) + 1, message));
    }

    /// A token that starts its line stands at one of the levels.
    fn token(&self, id: Id, subject: &str, levels: &Levels) {
        if self.leads(id) && !levels.accepts(self.column_of(id)) {
            self.note(self.tree.token(id).start, subject, false, levels);
        }
    }

    fn child_token(&self, id: Option<Id>, kind: &str, subject: &str, levels: &Levels) {
        if let Some(token) = id.and_then(|id| self.tree.child(id, kind)) {
            self.token(token, subject, levels);
        }
    }
}
