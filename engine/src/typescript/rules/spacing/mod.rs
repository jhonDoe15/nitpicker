//! `require-readable-spacing`: a blank line at each structural boundary between statements (after the imports,
//! between top-level declarations, around multi-line bindings, before control flow and after a block), with the fix
//! that inserts one before the line where the next statement, or a comment on its own line before it, starts.
mod boundaries;

use crate::typescript::ParsedFile;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::{Edit, Fixes};
use crate::typescript::rules::support::view::{Node, View};
use crate::typescript::strings::is_space;
use crate::typescript::types::text::is_line_break;
use boundaries::{Boundary, Kinds};
use oxc_ast::Comment;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "require-readable-spacing";
const ADVICE: &str = "A blank line at a structural boundary lets a reader see where one step ends; `--fix` inserts it and never removes a blank line.";
static DECLARATION_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.d\.[cm]?ts$").expect("pattern"));

fn message(boundary: Boundary) -> String {
    let text = match boundary {
        Boundary::AfterBlock => "Add a blank line after the block that ends on the line above.",
        Boundary::AfterImports => "Add a blank line between the imports and the code after them.",
        Boundary::ControlFlow => "Add a blank line before this control-flow statement.",
        Boundary::Declaration => "Add a blank line between these top-level declarations.",
        Boundary::MultilineBinding => "Add a blank line around a binding that spans several lines.",
    };
    format!("{text} {ADVICE}")
}

/// Where the line holding `offset` starts.
fn line_start(text: &str, offset: u32) -> u32 {
    text[..offset as usize]
        .char_indices()
        .rev()
        .find(|(_, character)| is_line_break(*character))
        .map_or(0, |(at, character)| (at + character.len_utf8()) as u32)
}

struct Sites<'c> {
    text: &'c str,
    comments: &'c [Comment],
    kinds: Kinds<'c>,
}

impl Sites<'_> {
    fn line(&self, offset: u32) -> u32 {
        self.kinds.lines.line(offset)
    }

    /// Whether a line after the previous statement's last line and before the next statement's first line is blank.
    fn has_blank_line(&self, previous: Node, next: Node) -> bool {
        let last = self.line(next.start());
        let mut at = previous.end() as usize;
        let mut line = self.line(previous.end());
        while line + 1 < last {
            let Some(found) = self.text[at..].find(is_line_break) else {
                return false;
            };
            let break_length = if self.text[at + found..].starts_with("\r\n") {
                2
            } else {
                self.text[at + found..].chars().next().map_or(1, char::len_utf8)
            };
            at += found + break_length;
            line += 1;
            let end = self.text[at..]
                .find(is_line_break)
                .map_or(self.text.len(), |found| at + found);
            if self.text[at..end].chars().all(is_space) {
                return true;
            }
        }
        false
    }

    /// The first comment between the statements that starts on a later line than the previous one ends.
    fn own_line_comment(&self, previous: Node, next: Node) -> Option<u32> {
        let previous_line = self.line(previous.end());
        self.comments
            .iter()
            .find(|comment| {
                comment.span.start >= previous.end()
                    && comment.span.end <= next.start()
                    && self.line(comment.span.start) > previous_line
            })
            .map(|comment| comment.span.start)
    }
}

/// A structural boundary between two statements on different lines.
struct Site<'v> {
    next: Node<'v>,
    boundary: Boundary,
    /// The comment on its own line that leads the next statement.
    comment: Option<u32>,
    blank: bool,
}

fn sites<'v>(sites: &Sites, statements: &[Node<'v>], top_level: bool) -> Vec<Site<'v>> {
    let mut found = Vec::new();
    for pair in statements.windows(2) {
        let (previous, next) = (pair[0], pair[1]);
        if sites.line(next.start()) == sites.line(previous.end()) {
            continue;
        }
        let comment = sites.own_line_comment(previous, next);
        let Some(boundary) = sites.kinds.between(previous, next, top_level, comment.is_some()) else {
            continue;
        };
        found.push(Site {
            next,
            boundary,
            comment,
            blank: sites.has_blank_line(previous, next),
        });
    }
    found
}

fn file_sites<'v>(file: &ParsedFile, view: &'v View) -> Vec<Site<'v>> {
    if DECLARATION_FILE.is_match(file.path) {
        return Vec::new();
    }
    let checked = Sites {
        text: file.text,
        comments: &file.program.comments,
        kinds: Kinds { lines: &file.lines },
    };
    let mut found = Vec::new();
    for node in std::iter::once(view.program()).chain(view.program().subtree()) {
        let (statements, top_level) = match node.kind() {
            "Program" => (node.nodes("body"), true),
            "BlockStatement" | "StaticBlock" => (node.nodes("body"), false),
            "SwitchCase" => (node.nodes("consequent"), false),
            _ => continue,
        };
        found.extend(sites(&checked, &statements, top_level));
    }
    found
}

/// Whether each structural boundary of the file has its blank line.
pub fn blank_boundaries(file: &ParsedFile, view: &View) -> Vec<bool> {
    file_sites(file, view).iter().map(|site| site.blank).collect()
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let file = context.file;
    for site in file_sites(file, view).into_iter().filter(|site| !site.blank) {
        let next = site.next;
        let start = line_start(file.text, site.comment.unwrap_or(next.start()));
        let fixes = Fixes::fix(vec![Edit::insert(start, "\n")]);
        context.report_fixing(RULE, (next.start(), Some(next.end())), message(site.boundary), &fixes);
    }
}
