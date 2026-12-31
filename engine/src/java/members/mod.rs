//! What a Java or Kotlin file declares, read from its tokens without a parser: brackets, the package and import
//! header, and the members of its types. A port of `languages/java/adapters/reuse/source/jvm-members.mts`,
//! `jvm-declarations.mts` and the member search of `jvm-definitions.mts`, on the same tokens.
mod header;
mod java;
mod kotlin;
#[cfg(test)]
mod tests;
mod tree;

pub use header::{ImportEntry, read_header};
pub use tree::{Found, MemberNames, Nested, top_level};

use crate::java::tokens::{Kind, Token};

pub const INTERFACE: &str = "interface";
const LITERAL_WORDS: [&str; 3] = ["true", "false", "null"];
const LITERAL_OPERATORS: [&str; 13] = ["+", "-", "*", "/", "%", "(", ")", "!", "~", "<<", "&", "|", "^"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub from: usize,
    pub to: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Member {
    pub start: usize,
    pub end: usize,
}

/// What the head of one member declares: its modifiers, kind and name, for a Kotlin type its keyword, and for a method
/// the index of its `(`.
#[derive(Clone, Debug, Default)]
pub struct MemberInfo<'a> {
    pub modifiers: Vec<&'a str>,
    pub kind: Option<&'static str>,
    pub name: Option<&'a str>,
    pub is_type: bool,
    pub keyword: Option<&'a str>,
    pub paren: Option<usize>,
}

impl MemberInfo<'_> {
    pub fn has(&self, modifier: &str) -> bool {
        self.modifiers.contains(&modifier)
    }
}

/// The tokens of one file and the index of the bracket that closes each opening bracket.
pub struct Layout<'t, 'a> {
    pub kotlin: bool,
    pub tokens: &'t [Token<'a>],
    close: Vec<Option<usize>>,
}

impl<'t, 'a> Layout<'t, 'a> {
    pub fn new(tokens: &'t [Token<'a>], kotlin: bool) -> Self {
        let mut close = vec![None; tokens.len()];
        let mut open: Vec<usize> = Vec::new();
        for (index, token) in tokens.iter().enumerate() {
            if token.kind != Kind::Operator {
                continue;
            }
            match token.text {
                "(" | "[" | "{" => open.push(index),
                closer @ (")" | "]" | "}") => {
                    if let Some(&top) = open.last()
                        && closer_of(tokens[top].text) == closer
                    {
                        open.pop();
                        close[top] = Some(index);
                    }
                }
                _ => {}
            }
        }
        Layout { kotlin, tokens, close }
    }

    pub fn text(&self, index: usize) -> &'a str {
        self.tokens.get(index).map_or("", |token| token.text)
    }

    pub fn closing(&self, index: usize) -> Option<usize> {
        self.close.get(index).copied().flatten()
    }

    pub fn skip_nested(&self, index: usize) -> usize {
        self.closing(index).filter(|end| *end > index).unwrap_or(index)
    }

    /// The indexes of `range` that are not inside a bracket opened in it.
    pub fn top_level(&self, range: Range) -> Vec<usize> {
        let mut indexes = Vec::new();
        let mut index = range.from;
        while index < range.to {
            indexes.push(index);
            index = self.skip_nested(index) + 1;
        }
        indexes
    }

    fn name_token(&self, index: usize) -> Option<&'a str> {
        self.tokens.get(index).map(|token| token.text)
    }

    /// The last identifier of the tokens from `from` up to `to`.
    fn last_name(&self, from: usize, to: usize) -> Option<&'a str> {
        let to = to.min(self.tokens.len());
        self.tokens
            .get(from..to)?
            .iter()
            .rfind(|token| token.kind == Kind::Identifier)
            .map(|token| token.text)
    }

    fn first_at(&self, range: Range, texts: &[&str]) -> Option<usize> {
        self.top_level(range)
            .into_iter()
            .find(|index| texts.contains(&self.text(*index)))
    }

    fn name_end(&self, from: usize) -> usize {
        let mut index = from;
        while matches!(self.text(index), "." | ":") {
            index += 2;
        }
        index
    }

    fn annotation_end(&self, at: usize) -> usize {
        let list = if self.text(at + 2) == ":" { at + 3 } else { at + 1 };
        if self.text(list) == "[" {
            return self.skip_nested(list) + 1;
        }
        let name = self.name_end(at + 2);
        if matches!(self.text(name), "(" | "[") {
            self.skip_nested(name) + 1
        } else {
            name
        }
    }

    fn starts_annotation(&self, index: usize) -> bool {
        self.text(index) == "@" && self.text(index + 1) != INTERFACE
    }

    /// The index after the annotations that start at `from`.
    pub fn annotations_end(&self, from: usize) -> usize {
        let mut index = from;
        while self.starts_annotation(index) {
            index = self.annotation_end(index);
        }
        index
    }

    /// The members of a type body, or of the file after its header.
    pub fn members(&self, range: Range) -> Vec<Member> {
        if self.kotlin {
            kotlin::members(self, range)
        } else {
            java::members(self, range)
        }
    }

    /// What the head of a member declares, if it is one.
    pub fn member(&self, member: Member) -> Option<MemberInfo<'a>> {
        if self.kotlin {
            kotlin::member(self, member)
        } else {
            Some(java::member(self, member))
        }
    }

    /// The body between the first top-level `{` of a member and its closing brace.
    pub fn body_of(&self, member: Member) -> Option<Range> {
        let open = self.first_at(
            Range {
                from: member.start,
                to: member.end,
            },
            &["{"],
        )?;
        let to = self.closing(open).map_or(open + 1, |close| close.max(open + 1));
        Some(Range { from: open + 1, to })
    }

    /// The tokens after the first top-level `=` of a member, without its closing `;`.
    pub fn initializer(&self, range: Range) -> &'t [Token<'a>] {
        let tokens = self.tokens;
        let end = if range.to > 0 && self.text(range.to - 1) == ";" {
            range.to - 1
        } else {
            range.to
        };
        match self.first_at(range, &["="]) {
            Some(assign) if assign + 1 < end => &tokens[assign + 1..end],
            _ => &[],
        }
    }
}

fn closer_of(opener: &str) -> &'static str {
    match opener {
        "(" => ")",
        "[" => "]",
        _ => "}",
    }
}

pub fn angle_step(text: &str) -> i64 {
    match text {
        "<" => 1,
        ">" => -1,
        _ => 0,
    }
}

/// Whether an initializer is made of literals and operators only.
pub fn is_literal(tokens: &[Token]) -> bool {
    !tokens.is_empty()
        && tokens.iter().all(|Token { kind, text, .. }| {
            matches!(kind, Kind::Number | Kind::Char)
                || (*kind == Kind::String && !text.contains('$'))
                || LITERAL_WORDS.contains(text)
                || LITERAL_OPERATORS.contains(text)
        })
}
