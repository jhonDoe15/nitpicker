//! The HTML tags of a documentation comment: which stay open, close nothing, or do not end. A `>` ends a tag wherever
//! it stands, also inside a quoted value.
use super::Doc;
use crate::java::checkstyle::added::module::Message;
use std::borrow::Cow;

const UNCLOSED: Message = Message::new("javadoc.unclosedHtml", "Unclosed HTML tag found: {0}");
const EXTRA: Message = Message::new("javadoc.extraHtml", "Extra HTML tag found: {0}");
const INCOMPLETE: Message = Message::new("javadoc.incompleteTag", "Incomplete HTML tag found: {0}");

/// Tags that need no end.
const SINGLE: [&str; 10] = ["br", "dd", "dt", "hr", "img", "li", "p", "td", "th", "tr"];
/// The other tags whose start is checked.
const PAIRED: [&str; 46] = [
    "a",
    "abbr",
    "acronym",
    "address",
    "area",
    "b",
    "bdo",
    "big",
    "blockquote",
    "caption",
    "cite",
    "code",
    "colgroup",
    "del",
    "dfn",
    "div",
    "dl",
    "em",
    "fieldset",
    "font",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "i",
    "ins",
    "kbd",
    "ol",
    "pre",
    "q",
    "samp",
    "small",
    "span",
    "strong",
    "sub",
    "sup",
    "table",
    "tbody",
    "tfoot",
    "thead",
    "tt",
    "u",
    "ul",
    "var",
];

/// How much of the line a message shows, in UTF-16 units.
const SHOWN: usize = 60;

pub struct Finding<'f> {
    pub line: usize,
    pub column: Option<usize>,
    pub message: Message,
    pub text: Cow<'f, str>,
}

struct Tag<'f> {
    line: usize,
    column: usize,
    name: &'f str,
    /// The line from the tag on.
    text: &'f str,
}

pub struct Html<'f> {
    pub findings: Vec<Finding<'f>>,
    open: Vec<Tag<'f>>,
}

enum Found<'f> {
    Tag { tag: Tag<'f>, is_end: bool, is_whole: bool },
    Cut { line: usize, text: &'f str },
}

impl<'f> Html<'f> {
    /// `parameters` are the type parameters of the declaration, which look like tags.
    pub fn of(doc: Doc<'f>, parameters: &[&str]) -> Self {
        let mut html = Html {
            findings: Vec::new(),
            open: Vec::new(),
        };
        for found in tags(doc) {
            match found {
                Found::Cut { line, text } => {
                    html.findings.push(Finding {
                        line,
                        column: None,
                        message: INCOMPLETE,
                        text: text.into(),
                    });
                    return html;
                }
                Found::Tag { is_whole: true, .. } => {}
                Found::Tag { tag, is_end: false, .. } if is_checked(tag.name) => html.open.push(tag),
                Found::Tag { is_end: false, .. } => {}
                Found::Tag { tag, .. } => html.close(tag, parameters),
            }
        }
        let open = std::mem::take(&mut html.open);
        html.report_open(open, parameters);
        html
    }

    fn close(&mut self, end: Tag<'f>, parameters: &[&str]) {
        let Some(at) = self
            .open
            .iter()
            .rposition(|tag| tag.name.eq_ignore_ascii_case(end.name))
        else {
            self.findings.push(told(&end, EXTRA));
            return;
        };
        let mut inside = self.open.split_off(at);
        inside.remove(0);
        inside.reverse();
        self.report_open(inside, parameters);
    }

    /// Reports the last of each run of tags with one name.
    fn report_open(&mut self, tags: Vec<Tag<'f>>, parameters: &[&str]) {
        let is_single = |name: &str| SINGLE.iter().any(|single| single.eq_ignore_ascii_case(name));
        let tags: Vec<_> = tags
            .into_iter()
            .filter(|tag| !is_single(tag.name) && !parameters.contains(&tag.name))
            .collect();
        for (at, tag) in tags.iter().enumerate() {
            if tags.get(at + 1).is_none_or(|next| next.name != tag.name) {
                self.findings.push(told(tag, UNCLOSED));
            }
        }
    }
}

fn told<'f>(tag: &Tag<'f>, message: Message) -> Finding<'f> {
    Finding {
        line: tag.line,
        column: Some(tag.column),
        message,
        text: shown(tag.text),
    }
}

/// The start of a text. A character of two units that the cut splits is written as `?`.
fn shown(text: &str) -> Cow<'_, str> {
    let mut units = 0;
    let Some((end, cut)) = text.char_indices().find(|(_, character)| {
        units += character.len_utf16();
        units > SHOWN
    }) else {
        return text.into();
    };
    match units - cut.len_utf16() < SHOWN {
        true => format!("{}?", &text[..end]).into(),
        false => text[..end].into(),
    }
}

fn is_checked(name: &str) -> bool {
    SINGLE
        .iter()
        .chain(&PAIRED)
        .any(|known| known.eq_ignore_ascii_case(name))
}

fn tags(doc: Doc<'_>) -> Vec<Found<'_>> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(start) = doc.text[at..].find('<').map(|next| at + next) {
        let rest = &doc.text[start..];
        if rest.starts_with("<!--") {
            let Some(end) = rest[2..].find("-->") else { break };
            at = start + 2 + end + "-->".len();
            continue;
        }
        if !rest[1..].starts_with(|c: char| c.is_alphabetic() || c == '/' || c == '\n') {
            at = start + 1;
            continue;
        }
        let (line, column, text) = place(doc, start);
        let Some(end) = rest.find('>') else {
            let text = doc.text.split('\n').nth(line - doc.line).unwrap_or_default();
            found.push(Found::Cut { line, text });
            break;
        };
        let inner = &rest[1..end];
        let named = inner.strip_prefix('/').unwrap_or(inner);
        let name_end = named.find(|c: char| !c.is_alphanumeric()).unwrap_or(named.len());
        found.push(Found::Tag {
            tag: Tag {
                line,
                column,
                name: &named[..name_end],
                text,
            },
            is_end: inner.starts_with('/'),
            is_whole: inner.ends_with('/'),
        });
        at = start + end + 1;
    }
    found
}

/// The line of an offset, its 0-based UTF-16 column there, and the rest of the line.
fn place(doc: Doc<'_>, at: usize) -> (usize, usize, &str) {
    let before = &doc.text[..at];
    let start = before.rfind('\n').map_or(0, |end| end + 1);
    (
        doc.line + before.matches('\n').count(),
        before[start..].encode_utf16().count(),
        doc.text[at..].split('\n').next().unwrap_or_default(),
    )
}
