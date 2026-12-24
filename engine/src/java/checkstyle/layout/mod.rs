//! The layout checks of Checkstyle, for a project whose code no formatter lays out. The checks are written from
//! Checkstyle's documentation and from what it reports.
mod around;
mod braces;
mod continuation;
mod generics;
mod imports;
mod lines;
mod spacing;

use super::javadoc::JNode;
use super::report::Report;
use super::tree::{Id, Tree};
use crate::engine::source::SourceFile;

const CHECKS: &str = "com.puppycrawl.tools.checkstyle.checks.";

/// Reports the layout findings of a file; false when the file has no tree to read them from.
pub fn check(file: &SourceFile, docs: &[(usize, JNode)], report: &mut Report) -> bool {
    let Some(tree) = Tree::of(file) else { return false };
    let layout = Layout { tree: &tree, docs, starts: line_starts(&file.text) };
    layout.tabs(report);
    layout.unused_imports(report);
    continuation::check(docs, report);
    for id in tree.ids() {
        layout.after(id, report);
        layout.around(id, report);
        layout.generic(id, report);
        layout.no_blank_before(id, report);
        layout.method_parenthesis(id, report);
        layout.inside_parentheses(id, report);
        layout.left_curly(id, report);
        layout.right_curly(id, report);
    }
    true
}

pub struct Layout<'t, 'f> {
    tree: &'t Tree<'f>,
    /// The documentation comments of declarations: where each starts, and its tree.
    docs: &'t [(usize, JNode)],
    /// The byte offset each line starts at.
    starts: Vec<usize>,
}

fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0).chain(text.match_indices('\n').map(|(at, _)| at + 1)).collect()
}

/// `Character.isWhitespace`.
fn is_blank(c: char) -> bool {
    matches!(c, '\u{1c}'..='\u{1f}') || c.is_whitespace() && !matches!(c, '\u{85}' | '\u{a0}' | '\u{2007}' | '\u{202f}')
}

impl<'f> Layout<'_, 'f> {
    /// The 0-based line of a byte offset.
    fn line(&self, at: usize) -> usize {
        self.starts.partition_point(|start| *start <= at) - 1
    }

    fn line_of(&self, id: Id) -> usize {
        self.line(self.tree.token(id).start)
    }

    fn line_text(&self, line: usize) -> &'f str {
        let end = self.starts.get(line + 1).map_or(self.tree.text.len(), |next| next - 1);
        &self.tree.text[self.starts[line]..end]
    }

    /// 0-based UTF-16 column of a byte offset.
    fn column(&self, at: usize) -> usize {
        self.tree.text[self.starts[self.line(at)]..at].encode_utf16().count()
    }

    /// The character before an offset on its line.
    fn char_before(&self, at: usize) -> Option<char> {
        self.tree.text[..at].chars().next_back().filter(|c| *c != '\n')
    }

    /// The character at an offset, unless the line ends there.
    fn char_at(&self, at: usize) -> Option<char> {
        self.tree.text[at..].chars().next().filter(|c| *c != '\n')
    }

    fn is_blank_before(&self, at: usize) -> bool {
        self.char_before(at).is_none_or(is_blank)
    }

    fn is_blank_at(&self, at: usize) -> bool {
        self.char_at(at).is_none_or(is_blank)
    }

    /// Whether only blanks stand before an offset on its line.
    fn starts_line(&self, at: usize) -> bool {
        self.tree.text[self.starts[self.line(at)]..at].chars().all(is_blank)
    }

    fn report(&self, at: usize, check: &str, message: String, report: &mut Report) {
        report.at(self.line(at) + 1, Some(self.column(at)), &format!("{CHECKS}{check}"), message);
    }
}
