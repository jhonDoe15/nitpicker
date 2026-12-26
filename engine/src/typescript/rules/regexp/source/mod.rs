//! `PatternSource` of the plugin: where the text of a pattern comes from, segment by segment, and the place in the
//! file each range of the pattern maps back to.
pub mod calls;
pub mod strings;
pub mod values;

use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::static_value::Js;
use crate::typescript::rules::support::view::Node;
use values::{
    dereference_owned, flatten_plus, is_regex_literal, plugin_static, property_name, regex_parts, string_literal,
};

/// A place in the file: the byte offset of a character, and how many UTF-16 units into it, one inside an astral
/// character whose surrogate halves a pattern without `u` reads apart.
pub type Place = (u32, u32);

pub struct Segment<'v> {
    pub node: Node<'v>,
    /// The segment's range in the pattern, in UTF-16 units.
    pub start: u32,
    pub end: u32,
}

pub struct Source<'v> {
    /// The expression the pattern was read from, owned variables followed.
    pub node: Node<'v>,
    pub value: String,
    pub segments: Vec<Segment<'v>>,
    /// The flags when the pattern is a regular expression object, and the literal that made it when owned.
    pub regexp: Option<(String, Option<Node<'v>>)>,
}

/// The UTF-16 length of a text.
fn units(text: &str) -> u32 {
    text.encode_utf16().count() as u32
}

/// The place `count` UTF-16 units after byte `from` of `text`.
pub fn place_after(text: &str, from: u32, count: u32) -> Place {
    let mut left = count;
    let mut at = from;
    for character in text[from as usize..].chars() {
        let width = character.len_utf16() as u32;
        if left < width {
            return (at, left);
        }
        left -= width;
        at += character.len_utf8() as u32;
    }
    (at, 0)
}

impl<'v> Source<'v> {
    /// `PatternSource.fromRegExpLiteral`.
    pub fn of_literal(literal: Node<'v>) -> Option<Source<'v>> {
        let regex = regex_of(literal)?;
        let (pattern, flags) = (regex.text("pattern")?.into_owned(), regex.text("flags")?.into_owned());
        let end = units(&pattern);
        let segments = vec![Segment {
            node: literal,
            start: 0,
            end,
        }];
        Some(Source {
            node: literal,
            value: pattern,
            segments,
            regexp: Some((flags, Some(literal))),
        })
    }

    /// `PatternSource.fromExpression`; `Err` when the pattern holds a lone surrogate, which the engine leaves to ESLint.
    pub fn of_expression(scopes: &Scopes<'_, 'v>, expression: Node<'v>) -> Result<Option<Source<'v>>, ()> {
        let expression = dereference_owned(scopes, expression);
        if is_regex_literal(expression) {
            return Ok(Source::of_literal(expression));
        }
        let flat = flatten_plus(scopes, expression);
        let mut segments = Vec::new();
        let mut value = String::new();
        for item in &flat {
            if item.is("PrivateIdentifier") {
                return Ok(None);
            }
            let Some(found) = plugin_static(scopes, *item) else {
                return Ok(None);
            };
            if let (Js::Regex(raw), 1) = (&found, flat.len()) {
                let Some((source, flags)) = regex_parts(raw) else {
                    return Ok(None);
                };
                let segments = vec![Segment {
                    node: *item,
                    start: 0,
                    end: units(source),
                }];
                return Ok(Some(Source {
                    node: *item,
                    value: source.to_string(),
                    segments,
                    regexp: Some((flags.to_string(), None)),
                }));
            }
            let Js::Str(text) = found else { return Ok(None) };
            if item.view.halves.any(&text) {
                return Err(());
            }
            let start = units(&value);
            segments.push(Segment {
                node: *item,
                start,
                end: start + units(&text),
            });
            value.push_str(&text);
        }
        Ok(Some(Source {
            node: expression,
            value,
            segments,
            regexp: None,
        }))
    }

    /// The literals only this pattern uses: `getOwnedRegExpLiterals`.
    pub fn owned_literals(&self) -> Vec<Node<'v>> {
        self.segments
            .iter()
            .filter_map(|segment| owned_literal(segment.node))
            .collect()
    }

    /// Whether `getReplaceRange` finds the range in the file: it lies in one segment written as a literal.
    pub fn replaceable(&self, text: &str, start: u32, end: u32) -> bool {
        let overlapping: Vec<&Segment> = self
            .segments
            .iter()
            .filter(|segment| segment.start < end && start < segment.end)
            .collect();
        matches!(overlapping.as_slice(), [segment] if replace_range(text, segment, start, end).is_some())
    }

    /// `getAstRange`, as places in `text`, the file.
    pub fn range(&self, text: &str, start: u32, end: u32) -> (Place, Place) {
        let overlapping: Vec<&Segment> = self
            .segments
            .iter()
            .filter(|segment| segment.start < end && start < segment.end)
            .collect();
        if let [segment] = overlapping.as_slice() {
            return replace_range(text, segment, start, end)
                .unwrap_or(((segment.node.start(), 0), (segment.node.end(), 0)));
        }
        let low = overlapping.iter().map(|segment| segment.node.start()).min();
        let high = overlapping.iter().map(|segment| segment.node.end()).max();
        match (low, high) {
            (Some(low), Some(high)) if low <= high => ((low, 0), (high, 0)),
            _ => ((self.node.start(), 0), (self.node.end(), 0)),
        }
    }
}

fn regex_of(literal: Node) -> Option<Node> {
    match literal.get("regex") {
        crate::typescript::rules::support::view::Value::Node(at) => Some(literal.view.at(at)),
        _ => None,
    }
}

/// `getOwnedRegExpLiteral`: a regular expression literal, or the one whose `.source` the segment reads.
fn owned_literal(node: Node) -> Option<Node> {
    if is_regex_literal(node) {
        return Some(node);
    }
    let object = node.node("object").filter(|_| node.is("MemberExpression"))?;
    (is_regex_literal(object) && property_name(None, node).as_deref() == Some("source")).then_some(object)
}

/// `PatternSegment.getReplaceRange`, as places.
fn replace_range(text: &str, segment: &Segment, start: u32, end: u32) -> Option<(Place, Place)> {
    if !(segment.start <= start && end <= segment.end) {
        return None;
    }
    let literal = owned_literal(segment.node).or_else(|| segment.node.is("Literal").then_some(segment.node))?;
    let (start, end) = (start - segment.start, end - segment.start);
    if is_regex_literal(literal) {
        let from = literal.start() + 1;
        return Some((place_after(text, from, start), place_after(text, from, end)));
    }
    let value = string_literal(literal)?;
    let (low, high) = strings::value_range(text, literal, units(&value), start, end)?;
    Some(((low, 0), (high, 0)))
}
