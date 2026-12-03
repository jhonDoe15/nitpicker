mod layout;
mod method;
mod paragraph;
mod summary;
mod tags;

use super::comments::Comment;
use super::javadoc::{Error, JNode};
use super::report::{JAVADOC, Report};
use crate::engine::source::SourceFile;
use tree_sitter::Node;

pub struct Doc<'a> {
    pub file: &'a SourceFile,
    pub comment: &'a Comment,
    pub root: &'a JNode,
    pub declaration: Node<'a>,
}

impl Doc<'_> {
    pub fn block_tags(&self) -> impl Iterator<Item = &JNode> {
        self.root
            .children
            .iter()
            .filter(|node| node.kind == "JAVADOC_BLOCK_TAG")
            .filter_map(|node| node.children.first())
    }
    pub fn last_line(&self) -> usize {
        self.comment.line + self.comment.body.matches('\n').count()
    }
}

pub fn tag_name(tag: &JNode) -> &str {
    tag.first("TAG_NAME").map_or("", |name| name.text.as_str())
}

pub fn source(check: &str) -> String {
    format!("{JAVADOC}{check}Check")
}

pub fn check(doc: &Doc, report: &mut Report) {
    layout::check(doc, report);
    tags::check(doc, report);
    summary::check(doc, report);
    paragraph::check(doc, report);
    method::check(doc, report);
}

/// The checks that read the parsed comment: on a comment the parser rejects, each of them reports the same parse
/// error instead of its own findings.
const TREE_CHECKS: [&str; 8] = [
    "AtclauseOrder",
    "JavadocLeadingAsteriskAlign",
    "JavadocMissingLeadingAsterisk",
    "JavadocParagraph",
    "NonEmptyAtclauseDescription",
    "RequireEmptyLineBeforeBlockTagGroup",
    "SingleLineJavadoc",
    "SummaryJavadoc",
];

/// Reports what Checkstyle reports on a comment its Javadoc parser rejects: the parse error once per tree check,
/// at the error's line and with no column. The checks that read the comment text rather than the tree still
/// report, so they run on an empty tree. Returns false when the error is not one the engine can word the way
/// Checkstyle does, so the caller hands the file to Checkstyle.
pub fn check_unparsed(doc: &Doc, error: &Error, report: &mut Report) -> bool {
    let Some((line, column, details)) = parse_error(doc, error) else {
        return false;
    };
    let message =
        format!("Javadoc comment at column {column} has parse error. Details: {details}");
    for check in TREE_CHECKS {
        report.at(line, None, &source(check), message.clone());
    }
    layout::content_location(doc, report);
    method::check(doc, report);
    true
}

/// Line, Checkstyle's column and wording of a parse error. A column counts characters, not UTF-16 units: from
/// just after `/**` on the first line of the comment, from the line start on the others. A stray end tag is
/// reported 1-based at its `<`, an unfinished construct 0-based at the closing `*/`.
fn parse_error(doc: &Doc, error: &Error) -> Option<(usize, usize, &'static str)> {
    let comment = doc.comment;
    let written = doc.file.as_written(comment.start..comment.end);
    if written.match_indices('\r').any(|(at, _)| written.as_bytes().get(at + 1) != Some(&b'\n')) {
        return None;
    }
    let lines: Vec<&str> = comment.body.split('\n').collect();
    let (line, column, details) = match error {
        Error::StrayEndTag { line, col } => {
            let index = line.checked_sub(comment.line)?;
            let base = if index == 0 { comment.col + 3 } else { 0 };
            let target = col.saturating_sub(base);
            let (mut units, mut before) = (0, 0);
            for c in lines.get(index)?.chars() {
                if units >= target {
                    break;
                }
                units += c.len_utf16();
                before += 1;
            }
            let details = "no viable alternative at input '</' while parsing HTML_ELEMENT";
            (*line, before + 1, details)
        }
        Error::OpenInlineTag => (
            comment.line + lines.len() - 1,
            lines.last()?.chars().count(),
            "mismatched input '<EOF>' expecting JAVADOC_INLINE_TAG_END while parsing INLINE_TAG",
        ),
        Error::OpenHtmlComment => (
            comment.line + lines.len() - 1,
            lines.last()?.chars().count(),
            "mismatched input '<EOF>' expecting '-->' while parsing HTML_COMMENT",
        ),
        Error::Other => return None,
    };
    Some((line, column, details))
}

/// Whether Checkstyle hangs the comment on the declaration, its modifiers or its type rather than deeper: a
/// declaration that starts with type parameters or a qualified type gets the comment on those nodes.
pub fn comment_on_declaration(declaration: Node) -> bool {
    let Some(first) = declaration.child(0) else {
        return true;
    };
    match first.kind() {
        "type_parameters" => false,
        "modifiers" => true,
        _ => !qualified(first),
    }
}

fn qualified(node: Node) -> bool {
    match node.kind() {
        "scoped_type_identifier" => true,
        "generic_type" | "array_type" => node.child(0).is_some_and(qualified),
        _ => false,
    }
}
