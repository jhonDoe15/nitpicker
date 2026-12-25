//! Brackets, the package and import header, and the members of a Java body: a port of the Java half of
//! `languages/java/adapters/reuse/source/jvm-members.mts` and `jvm-declarations.mts`, on the same tokens.
use super::lexer::Token;
use serde::Serialize;
use std::collections::BTreeSet;

pub const INTERFACE: &str = "interface";
const JAVA_MODIFIERS: [&str; 15] = [
    "public",
    "protected",
    "private",
    "static",
    "final",
    "abstract",
    "native",
    "synchronized",
    "transient",
    "volatile",
    "strictfp",
    "default",
    "sealed",
    "non",
    "-",
];
const JAVA_MEMBER_MARKS: [&str; 4] = ["(", "=", ";", "{"];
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

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ImportEntry {
    pub path: String,
    pub wildcard: bool,
    #[serde(rename = "static")]
    pub is_static: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
}

/// What the head of one member declares: its modifiers, kind and name, and for a method the index of its `(`.
#[derive(Clone, Debug)]
pub struct MemberInfo {
    pub modifiers: BTreeSet<String>,
    pub kind: Option<&'static str>,
    pub name: Option<String>,
    pub is_type: bool,
    pub paren: Option<usize>,
}

/// The tokens of one file and the index of the bracket that closes each opening bracket.
pub struct Layout<'a> {
    pub tokens: &'a [Token],
    close: Vec<Option<usize>>,
}

impl<'a> Layout<'a> {
    pub fn new(tokens: &'a [Token]) -> Self {
        let mut close = vec![None; tokens.len()];
        let mut open: Vec<usize> = Vec::new();
        for (index, token) in tokens.iter().enumerate() {
            if token.kind != "operator" {
                continue;
            }
            match token.text.as_str() {
                "(" | "[" | "{" => open.push(index),
                closer @ (")" | "]" | "}") => {
                    if let Some(&top) = open.last()
                        && closer_of(&tokens[top].text) == closer
                    {
                        open.pop();
                        close[top] = Some(index);
                    }
                }
                _ => {}
            }
        }
        Layout { tokens, close }
    }

    pub fn text(&self, index: usize) -> &str {
        self.tokens.get(index).map_or("", |token| token.text.as_str())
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
        let name = self.name_end(if self.text(at + 1) == "[" { at + 1 } else { at + 2 });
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
    pub fn initializer(&self, range: Range) -> &'a [Token] {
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

    /// The members of a class body, or of the file after its header: each ends at a `;` or a closing brace that
    /// is not part of an initializer.
    pub fn members(&self, range: Range) -> Vec<Member> {
        let mut members = Vec::new();
        let mut start = range.from;
        for index in self.top_level(range) {
            let end = self.member_end(start, index);
            if let Some(end) = end
                && end - start > 1
            {
                members.push(Member { start, end });
            }
            start = end.unwrap_or(start);
        }
        members
    }

    fn member_end(&self, start: usize, index: usize) -> Option<usize> {
        match self.text(index) {
            "{" if !self.is_initializer_brace(start, index) => Some(self.skip_nested(index) + 1),
            ";" => Some(index + 1),
            _ => None,
        }
    }

    fn is_initializer_brace(&self, start: usize, index: usize) -> bool {
        self.top_level(Range { from: start, to: index })
            .into_iter()
            .any(|at| matches!(self.text(at), "=" | "->"))
    }

    fn modifiers(&self, from: usize) -> (BTreeSet<String>, usize) {
        let mut modifiers = BTreeSet::new();
        let mut index = from;
        loop {
            let text = self.text(index);
            if text == "@" && self.text(index + 1) != INTERFACE {
                index = self.annotations_end(index);
            } else if JAVA_MODIFIERS.contains(&text) {
                modifiers.insert(text.to_string());
                index += 1;
            } else {
                return (modifiers, index);
            }
        }
    }

    fn declares_several(&self, range: Range) -> bool {
        let (mut depth, mut assigned) = (0_i64, false);
        for index in self.top_level(range) {
            let text = self.text(index);
            if !assigned {
                depth += angle_step(text);
            }
            assigned = assigned || text == "=";
            if text == "," && depth == 0 {
                return true;
            }
        }
        false
    }

    fn token_name(&self, index: usize) -> Option<String> {
        self.tokens.get(index).map(|token| token.text.clone())
    }

    /// What the head of a member declares.
    pub fn member(&self, member: Member) -> MemberInfo {
        let (modifiers, index) = self.modifiers(member.start);
        let info = |kind: Option<&'static str>, name: Option<String>, is_type: bool, paren: Option<usize>| MemberInfo {
            modifiers: modifiers.clone(),
            kind,
            name,
            is_type,
            paren,
        };
        let text = self.text(index);
        if text == "@" && self.text(index + 1) == INTERFACE {
            return info(Some("type"), self.token_name(index + 2), true, None);
        }
        if let Some(kind) = java_type(text) {
            return info(Some(kind), self.token_name(index + 1), true, None);
        }
        let mark = self.first_at(
            Range {
                from: index,
                to: member.end,
            },
            &JAVA_MEMBER_MARKS,
        );
        if let Some(paren) = mark.filter(|mark| self.text(*mark) == "(") {
            let name = paren.checked_sub(1).and_then(|before| self.token_name(before));
            return info(Some("function"), name, false, Some(paren));
        }
        let to = mark.unwrap_or(member.end);
        let name = (index..to.min(self.tokens.len()))
            .rev()
            .find(|at| self.tokens[*at].kind == "identifier");
        let several = self.declares_several(Range {
            from: index,
            to: member.end,
        });
        info(
            Some(if several { "fields" } else { "field" }),
            name.and_then(|at| self.token_name(at)),
            false,
            None,
        )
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

fn java_type(text: &str) -> Option<&'static str> {
    match text {
        "class" | "record" => Some("class"),
        "enum" => Some("enum"),
        INTERFACE => Some(INTERFACE),
        _ => None,
    }
}

/// Whether an initializer is made of literals and operators only.
pub fn is_literal(tokens: &[Token]) -> bool {
    !tokens.is_empty()
        && tokens.iter().all(|Token { kind, text, .. }| {
            matches!(*kind, "number" | "char")
                || (*kind == "string" && !text.contains('$'))
                || LITERAL_WORDS.contains(&text.as_str())
                || LITERAL_OPERATORS.contains(&text.as_str())
        })
}

/// The package name, the imports and the index of the first token after them.
pub struct Header {
    pub package_name: String,
    pub imports: Vec<ImportEntry>,
    pub end: usize,
}

fn is_name_part(token: Option<&Token>) -> bool {
    token.is_some_and(|token| token.kind == "identifier" || token.text == "*")
}

fn dotted_name(layout: &Layout, index: usize) -> (Vec<String>, usize) {
    let tokens = layout.tokens;
    let mut parts = Vec::new();
    let mut position = index;
    while is_name_part(tokens.get(position)) {
        parts.push(layout.text(position).to_string());
        if layout.text(position + 1) != "." {
            break;
        }
        position += 2;
    }
    let end = if is_name_part(tokens.get(position)) {
        position + 1
    } else {
        index.max(position.saturating_sub(1))
    };
    (parts, end)
}

fn import_at(layout: &Layout, index: usize) -> (ImportEntry, usize) {
    let is_static = layout.text(index + 1) == "static";
    let (mut parts, end) = dotted_name(layout, index + if is_static { 2 } else { 1 });
    let wildcard = parts.last().is_some_and(|part| part == "*");
    if wildcard {
        parts.pop();
    }
    let aliased = layout.text(end) == "as"
        && layout
            .tokens
            .get(end + 1)
            .is_some_and(|token| token.kind == "identifier");
    let alias = aliased.then(|| layout.text(end + 1).to_string());
    (
        ImportEntry {
            path: parts.join("."),
            wildcard,
            is_static,
            alias,
        },
        if aliased { end + 2 } else { end },
    )
}

pub fn read_header(layout: &Layout) -> Header {
    let mut header = Header {
        package_name: String::new(),
        imports: Vec::new(),
        end: 0,
    };
    let mut position = 0;
    loop {
        let index = layout.annotations_end(position);
        let next = match layout.text(index) {
            "package" => {
                let (parts, end) = dotted_name(layout, index + 1);
                header.package_name = parts.join(".");
                end
            }
            "import" => {
                let (entry, end) = import_at(layout, index);
                header.imports.push(entry);
                end
            }
            ";" => index + 1,
            _ => return header,
        };
        header.end = next;
        position = next;
    }
}
