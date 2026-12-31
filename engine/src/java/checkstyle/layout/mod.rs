//! The layout checks of Checkstyle, for a project whose code no formatter lays out. The checks are written from
//! Checkstyle's documentation and from what it reports.
mod around;
mod braces;
mod generics;
mod spacing;
mod text;

use super::indentation;
use super::javadoc::{self, JNode};
use super::jdoc::parse_error;
use super::position::documented;
use super::report::Report;
use super::tree::{Id, Tree};
use super::{CheckstyleLayout, javadoc_comments};
use crate::engine::FileRule;
use crate::engine::source::SourceFile;

/// The package of the check classes.
pub const CHECKS: &str = "com.puppycrawl.tools.checkstyle.checks.";

pub const TYPES: &[&str] = &["CLASS_DEF", "INTERFACE_DEF", "ANNOTATION_DEF", "ENUM_DEF", "RECORD_DEF"];

const PARSED_COMMENT_CHECKS: [&str; 2] = [
    "imports.UnusedImportsCheck",
    "javadoc.JavadocTagContinuationIndentationCheck",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Width {
    Two,
    Four,
}

impl Width {
    pub fn rule(self) -> &'static str {
        match self {
            Width::Two => "CheckstyleLayout2",
            Width::Four => "CheckstyleLayout4",
        }
    }
}

pub fn rules() -> Vec<Box<dyn FileRule>> {
    [None, Some(Width::Two), Some(Width::Four)]
        .into_iter()
        .map(|width| Box::new(CheckstyleLayout(width)) as Box<dyn FileRule>)
        .collect()
}

pub fn check(file: &SourceFile, width: Option<Width>, report: &mut Report) -> bool {
    let Some(tree) = Tree::of(file) else { return false };
    let parsing_checks = PARSED_COMMENT_CHECKS.map(|check| format!("{CHECKS}{check}"));
    let Some(docs) = documentation(file, &parsing_checks, report) else {
        return false;
    };
    let layout = Layout::of(file, &tree, &docs);
    layout.tabs(report);
    let unused = |path: &str| format!("Unused import - {path}.");
    layout.unused_imports(&parsing_checks[0], unused, report);
    text::continuation::check(&docs, report);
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
    if let Some(width) = width {
        indentation::check(&tree, width, report);
    }
    true
}

/// The parsed documentation comments; a comment that does not parse is reported for each of the checks that read it.
pub fn documentation(file: &SourceFile, checks: &[String], report: &mut Report) -> Option<Vec<(usize, JNode)>> {
    let root = file.tree.root_node();
    let mut docs = Vec::new();
    for comment in javadoc_comments(&file.text) {
        if documented(&file.text, root, &comment).is_none() {
            continue;
        }
        match javadoc::parse(&comment.body, comment.line, comment.col + 3) {
            Ok(parsed) => docs.push((comment.start, parsed.root)),
            Err(error) => {
                let (line, message) = parse_error(&comment, &error)?;
                for check in checks {
                    report.at(line, None, check, message.clone());
                }
            }
        }
    }
    Some(docs)
}

pub struct Layout<'t, 'f> {
    pub tree: &'t Tree<'f>,
    /// The documentation comments of declarations: where each starts, and its tree.
    docs: &'t [(usize, JNode)],
    /// The byte offset each line starts at.
    starts: Vec<usize>,
}

pub fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect()
}

/// `Character.isWhitespace`.
pub fn is_blank(c: char) -> bool {
    matches!(c, '\u{1c}'..='\u{1f}') || c.is_whitespace() && !matches!(c, '\u{85}' | '\u{a0}' | '\u{2007}' | '\u{202f}')
}

impl<'t, 'f> Layout<'t, 'f> {
    pub fn of(file: &SourceFile, tree: &'t Tree<'f>, docs: &'t [(usize, JNode)]) -> Self {
        let starts = line_starts(&file.text);
        Layout { tree, docs, starts }
    }

    /// The 0-based line of a byte offset.
    fn line(&self, at: usize) -> usize {
        self.starts.partition_point(|start| *start <= at) - 1
    }

    pub fn line_of(&self, id: Id) -> usize {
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

    pub fn has_modifier(&self, id: Id, kind: &str) -> bool {
        let modifiers = self.tree.child(id, "MODIFIERS");
        modifiers.is_some_and(|modifiers| self.tree.child(modifiers, kind).is_some())
    }

    /// The names of a `DOT` or `IDENT` token joined by dots; `None` when anything else stands between them.
    pub fn dotted(&self, id: Id) -> Option<String> {
        match (self.tree.kind(id), self.tree.children(id)) {
            ("DOT", [qualifier, name, ..]) => Some(format!("{}.{}", self.dotted(*qualifier)?, self.dotted(*name)?)),
            ("IDENT" | "STAR", _) => Some(self.tree.text(id).to_string()),
            _ => None,
        }
    }

    /// Reports a token for a check named in full.
    pub fn report_from(&self, id: Id, source: &str, message: String, report: &mut Report) {
        self.report_at(self.tree.token(id).start, source, message, report);
    }

    fn report(&self, at: usize, check: &str, message: String, report: &mut Report) {
        self.report_at(at, &format!("{CHECKS}{check}"), message, report);
    }

    fn report_at(&self, at: usize, source: &str, message: String, report: &mut Report) {
        report.at(self.line(at) + 1, Some(self.column(at)), source, message);
    }
}
