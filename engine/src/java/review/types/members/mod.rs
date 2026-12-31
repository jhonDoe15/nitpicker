//! The members of a type body one after the other.
mod methods;

use super::Kind;
use super::fields::{Field, fields_of};
use crate::java::review::source::{At, Source, Span};
pub use methods::Method;

pub enum Member<'a> {
    Method(Method<'a>),
    Fields(Vec<Field<'a>>),
    Type { kind: Kind, keyword: At, body: Span },
    Other,
}

struct Head {
    /// Where the scan stopped: at the `;` or `{` of the member, or at the keyword of a type.
    end: At,
    paren: Option<At>,
    kind: Option<Kind>,
}

fn skip_annotations(source: &Source, from: At) -> At {
    let mut at = from;
    while source.text(at) == "@" && source.text(at + 1) != "interface" {
        let mut end = at + 2;
        while source.text(end) == "." {
            end += 2;
        }
        let close = source.partner(end);
        at = match source.text(end) {
            "(" if close < 0 => source.len(),
            "(" => close + 1,
            _ => end.min(source.len()),
        };
    }
    at
}

fn kind_at(source: &Source, index: At) -> Option<Kind> {
    let kind = match source.text(index) {
        "class" => Kind::Class,
        "interface" => Kind::Interface,
        "enum" => Kind::Enum,
        "record" if matches!(source.text(index + 2), "(" | "<") => Kind::Record,
        _ => return None,
    };
    (source.text(index - 1) != "." && source.is_name(index + 1)).then_some(kind)
}

fn head_of(source: &Source, start: At) -> Head {
    let (mut paren, mut assigned) = (None, false);
    for step in source.forward(start) {
        let index = step.index;
        let text = source.text(index);
        let ends = text == ";" || (text == "{" && !assigned);
        let kind = if ends || assigned { None } else { kind_at(source, index) };
        if ends || kind.is_some() {
            return Head {
                end: index,
                paren,
                kind,
            };
        }
        assigned |= text == "=";
        if text == "(" && !assigned {
            paren.get_or_insert(index);
        }
    }
    Head {
        end: source.len(),
        paren,
        kind: None,
    }
}

/// The first of the texts outside the brackets that open after `from`, or the end of the file.
fn first_top(source: &Source, from: At, wanted: impl Fn(&str) -> bool) -> At {
    source
        .forward(from)
        .map(|step| step.index)
        .find(|index| wanted(source.text(*index)))
        .unwrap_or(source.len())
}

/// The member that starts at `from`, and one past its last token.
pub fn member_at<'a>(source: &Source<'a>, from: At) -> (Member<'a>, At) {
    let start = skip_annotations(source, from);
    let Head { end, paren, kind } = head_of(source, start);
    if let Some(kind) = kind {
        let open = first_top(source, end, |text| text == "{");
        let close = if open < source.len() {
            source.partner(open)
        } else {
            open
        };
        let body = Span::new(open + 1, close);
        let keyword = end;
        return (Member::Type { kind, keyword, body }, close + 1);
    }
    let after = if source.text(end) == "{" {
        source.partner(end) + 1
    } else {
        end + 1
    };
    if let Some(open) = paren.filter(|paren| *paren > start) {
        return (Member::Method(methods::method_of(source, start, open)), after);
    }
    if paren.is_some() || end <= start {
        return (Member::Other, after);
    }
    let generated = source.has_text(Span::new(from, start), |text| text == "Delegate");
    let fields = fields_of(source, Span::new(start, end), generated);
    let member = if fields.is_empty() {
        Member::Other
    } else {
        Member::Fields(fields)
    };
    (member, after)
}
