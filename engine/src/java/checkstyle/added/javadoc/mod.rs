//! The added checks that read a documentation comment as lines of text. They take the comment that ends on the line
//! above a declaration, blank lines and ordinary comments between them skipped.
mod html;
mod scope;
pub mod style;
mod tags;
pub mod types;

use crate::java::checkstyle::comments::{Range, all_comments, has_wide_character_beside_comment};
use crate::java::checkstyle::layout::{Layout, is_blank};
use crate::java::checkstyle::tree::Id;

/// More than one block comment on a line, where the engine does not know which one Checkstyle takes.
pub struct Unclear;

pub struct Comments<'f> {
    text: &'f str,
    documentation: Vec<Range>,
    ordinary: Vec<Range>,
    lines: Vec<Range>,
}

/// A documentation comment, `/**` and `*/` included.
#[derive(Clone, Copy)]
pub struct Doc<'f> {
    /// The 1-based line it starts on.
    pub line: usize,
    pub text: &'f str,
}

impl<'f> Doc<'f> {
    /// Its lines with their 1-based numbers.
    pub fn lines(self) -> impl Iterator<Item = (usize, &'f str)> {
        self.text
            .split('\n')
            .enumerate()
            .map(move |(at, text)| (self.line + at, text))
    }
}

impl<'f> Comments<'f> {
    /// `None` when the text has characters whose columns Checkstyle counts in two ways.
    pub fn of(text: &'f str) -> Option<Self> {
        if has_wide_character_beside_comment(text) {
            return None;
        }
        let (documentation, ordinary) = all_comments(text)
            .into_iter()
            .partition(|comment| text[comment.clone()].starts_with("/**") && comment.len() > "/**/".len());
        let mut start = 0;
        let lines = text.split('\n').map(|line| {
            let range = start..start + line.len();
            start = range.end + 1;
            range
        });
        Some(Comments {
            text,
            documentation,
            ordinary,
            lines: lines.collect(),
        })
    }

    /// The comment that documents the declaration starting at a token.
    pub fn before(&self, layout: &Layout, id: Id) -> Result<Option<Doc<'f>>, Unclear> {
        for line in self.lines[..first_line(layout, id)].iter().rev() {
            let mut ending = touching(&self.documentation, line).filter(|comment| comment.end <= line.end);
            let mut blocks =
                touching(&self.ordinary, line).filter(|comment| self.text[comment.start..].starts_with("/*"));
            let (ending, block) = (
                (ending.next(), ending.next().is_some()),
                (blocks.next(), blocks.next().is_some()),
            );
            match (ending, block) {
                ((Some(doc), false), (None, _)) => return Ok(Some(self.doc(doc))),
                ((Some(_), _), _) | (_, (_, true)) => return Err(Unclear),
                (_, (Some(block), _)) if self.holds_opening(block) => return Err(Unclear),
                (_, (Some(block), _)) if self.is_alone(block) => {}
                (_, (Some(_), _)) => return Ok(None),
                _ if self.is_passed_over(line) => {}
                _ => return Ok(None),
            }
        }
        Ok(None)
    }

    fn doc(&self, comment: &Range) -> Doc<'f> {
        Doc {
            line: self.lines.partition_point(|line| line.end < comment.start) + 1,
            text: &self.text[comment.clone()],
        }
    }

    /// Whether an ordinary comment holds text that looks like the start of a documentation comment.
    fn holds_opening(&self, comment: &Range) -> bool {
        comment.len() > "/**/".len() && self.text[comment.clone()].contains("/**")
    }

    fn is_alone(&self, comment: &Range) -> bool {
        let before = self.text[..comment.start].rsplit('\n').next().unwrap_or_default();
        let after = self.text[comment.end..].split('\n').next().unwrap_or_default();
        before.chars().chain(after.chars()).all(is_blank)
    }

    /// Whether a line is blank or holds only a line comment.
    fn is_passed_over(&self, line: &Range) -> bool {
        let text = &self.text[line.clone()];
        let first = text.trim_start_matches(is_blank);
        let start = line.end - first.len();
        first.is_empty() || self.ordinary.iter().any(|comment| comment.start == start)
    }
}

/// A blank of `java.util.regex`: `\s`.
fn is_space(character: char) -> bool {
    matches!(character, ' ' | '\t'..='\r')
}

fn touching<'c>(comments: &'c [Range], line: &'c Range) -> impl Iterator<Item = &'c Range> {
    let first = comments.partition_point(|comment| comment.end <= line.start);
    comments[first..].iter().take_while(|comment| comment.start < line.end)
}

/// The 0-based line of the first token of a declaration, annotations included.
fn first_line(layout: &Layout, id: Id) -> usize {
    let below = std::iter::successors(Some(id), |at| layout.tree.first(*at));
    below.map(|at| layout.line_of(at)).min().unwrap_or(0)
}
