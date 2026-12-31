//! Which names and calls can hold the largest `int` or `long`.
use super::carriers::{Carriers, NumberKind};
use crate::java::review::source::{At, Frame, Source, Span};
use crate::java::tokens::Kind;
use std::borrow::Cow;

/// Where a value stands: the file, by its number, and the method it lies in.
#[derive(Clone, Copy)]
pub struct Place<'s, 'a> {
    pub source: &'s Source<'a>,
    pub file: usize,
    pub frame: Option<usize>,
}

#[derive(PartialEq, Eq)]
enum Qualifier {
    None,
    This,
    /// A name behind a type, such as `Limits.NONE`.
    Type,
    Member,
}

pub struct Reference<'a> {
    pub name: Cow<'a, str>,
    /// The method called, without its accessor prefix taken off; empty when it is no call.
    callee: &'a str,
    qualifier: Qualifier,
    max: Option<NumberKind>,
    pub end: At,
}

fn literal_kind(text: &str) -> Option<NumberKind> {
    let plain = text.replace('_', "");
    let digits = plain.strip_suffix(['l', 'L']).unwrap_or(&plain);
    let hexadecimal = digits.strip_prefix("0x").or_else(|| digits.strip_prefix("0X"));
    let value = match hexadecimal {
        Some(hexadecimal) if hexadecimal.bytes().all(|byte| byte.is_ascii_hexdigit()) => {
            u128::from_str_radix(hexadecimal, 16)
        }
        None if digits.bytes().all(|byte| byte.is_ascii_digit()) => digits.parse(),
        _ => return None,
    };
    match value {
        Ok(0x7FFF_FFFF) => Some(NumberKind::Int),
        Ok(0x7FFF_FFFF_FFFF_FFFF) => Some(NumberKind::Long),
        _ => None,
    }
}

/// `limit` for `getLimit` and `isLimit`; any other name as it is.
pub fn accessor_name(name: &str) -> Cow<'_, str> {
    let property = name.strip_prefix("get").or_else(|| name.strip_prefix("is"));
    match property {
        Some(property) if property.starts_with(|first: char| first.is_ascii_uppercase()) => {
            Cow::Owned(property[..1].to_ascii_lowercase() + &property[1..])
        }
        _ => Cow::Borrowed(name),
    }
}

/// The names of a dotted chain that starts at `index`, and the token after it.
fn chain_at<'a>(source: &Source<'a>, index: At) -> (Vec<&'a str>, At) {
    let (mut parts, mut at) = (Vec::new(), index);
    let mut position = index;
    while source.is_name(position) {
        parts.push(source.text(position));
        at = position + 1;
        if source.text(at) != "." {
            break;
        }
        position += 2;
    }
    (parts, at)
}

fn qualifier_of(parts: &[&str]) -> Qualifier {
    match parts {
        [_] => Qualifier::None,
        ["this", _] => Qualifier::This,
        [owners @ .., _]
            if owners
                .iter()
                .all(|part| part.starts_with(|first: char| first.is_ascii_uppercase())) =>
        {
            Qualifier::Type
        }
        _ => Qualifier::Member,
    }
}

fn max_named(parts: &[&str]) -> Option<NumberKind> {
    match parts {
        ["Integer" | "Int", "MAX_VALUE"] => Some(NumberKind::Int),
        ["Long", "MAX_VALUE"] => Some(NumberKind::Long),
        _ => None,
    }
}

pub fn reference_at<'a>(source: &Source<'a>, index: At) -> Option<Reference<'a>> {
    let (parts, at) = chain_at(source, index);
    let last = *parts.last()?;
    let accessor = source.text(at) == "(" && source.text(at + 1) == ")";
    if !accessor && matches!(source.text(at), "(" | "[" | "::" | "++" | "--") {
        return None;
    }
    Some(Reference {
        name: if accessor {
            accessor_name(last)
        } else {
            Cow::Borrowed(last)
        },
        callee: if accessor { last } else { "" },
        qualifier: if accessor {
            Qualifier::Member
        } else {
            qualifier_of(&parts)
        },
        max: max_named(&parts),
        end: at + if accessor { 2 } else { 0 },
    })
}

fn is_no_type(text: &str) -> bool {
    matches!(
        text,
        "return"
            | "new"
            | "throw"
            | "else"
            | "case"
            | "in"
            | "is"
            | "as"
            | "do"
            | "yield"
            | "assert"
            | "instanceof"
            | "throws"
    )
}

fn declares_at(source: &Source, index: At) -> bool {
    let before = source.text(index - 1);
    if source.kotlin {
        return matches!(before, "val" | "var");
    }
    if before == "]" && source.text(index - 2) == "[" {
        return true;
    }
    let named = source.is_name(index - 1) && !is_no_type(before);
    let generic = before == ">" && source.text(index + 1) == "=";
    (named || generic) && source.text(index - 2) != "."
}

fn is_shadowed(source: &Source, frame: &Frame, name: &str) -> bool {
    frame.has_param(name)
        || (frame.body.from + 1..frame.body.to).any(|index| source.text(index) == name && declares_at(source, index))
}

fn unqualified(carriers: &Carriers, place: &Place, name: &str) -> Option<NumberKind> {
    if let Some(frame) = place.frame {
        let local = carriers.in_method(place.file, frame, name);
        if local.is_some() || is_shadowed(place.source, &place.source.frames[frame], name) {
            return local;
        }
    }
    let shared = || place.source.kotlin.then(|| carriers.at_top_level(name)).flatten();
    carriers.in_file(place.file, name).or_else(shared)
}

pub fn lookup(carriers: &Carriers, place: &Place, reference: &Reference) -> Option<NumberKind> {
    let name = reference.name.as_ref();
    if reference.max.is_some() {
        return reference.max;
    }
    match reference.qualifier {
        Qualifier::Type => carriers.in_any_file(name),
        Qualifier::Member => {
            let paged = (name == "pageSize")
                .then(|| place.frame.and_then(|frame| carriers.page_size(place.file, frame)))
                .flatten();
            paged.or_else(|| {
                if reference.callee.is_empty() {
                    return carriers.in_file(place.file, name);
                }
                let declared = place.source.frames.iter().any(|frame| frame.name == reference.callee);
                declared.then(|| carriers.in_any_file(reference.callee)).flatten()
            })
        }
        Qualifier::This => carriers.in_file(place.file, name),
        Qualifier::None => unqualified(carriers, place, name),
    }
}

fn plain_kind(carriers: &Carriers, place: &Place, span: Span) -> Option<NumberKind> {
    if span.len() == 1 && place.source.is(span.from, Kind::Number) {
        return literal_kind(place.source.text(span.from));
    }
    let reference = reference_at(place.source, span.from).filter(|reference| reference.end == span.to)?;
    lookup(carriers, place, &reference)
}

/// The two results of a conditional expression.
fn branches_of(source: &Source, span: Span) -> Option<[Span; 2]> {
    let mut top = source.top_level(span);
    let question = top.find(|index| source.text(*index) == "?")?;
    let colon = top.find(|index| source.text(*index) == ":")?;
    Some([Span::new(question + 1, colon), Span::new(colon + 1, span.to)])
}

pub fn value_kind(carriers: &Carriers, place: &Place, span: Span) -> Option<NumberKind> {
    plain_kind(carriers, place, span).or_else(|| {
        branches_of(place.source, span)?
            .into_iter()
            .find_map(|branch| plain_kind(carriers, place, branch))
    })
}
