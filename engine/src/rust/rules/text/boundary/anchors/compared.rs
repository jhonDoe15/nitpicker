//! Comparisons of the bytes at an offset with ASCII ones: `bytes[at] == b'.'`, `bytes.get(at..at + 2) != Some(b"//")`.
use super::super::guard::split;
use super::super::is_bytes_of;
use super::ascii;
use crate::rust::rules::support::{View, arguments, callee, receiver};

/// The offset `name + step` into `base`, as its slice writes it, with the character that was bound together with it.
pub struct Offset<'v> {
    pub node: u32,
    pub base: &'v str,
    pub named: Option<(&'v str, usize)>,
    pub element: Option<&'v str>,
}

impl Offset<'_> {
    /// Whether the offset stands at one of the ends of the `width` ASCII bytes from `place` on, or between them.
    fn is_among(&self, view: &View, place: u32, width: usize) -> bool {
        let near = || {
            let ((name, step), (other, from)) = (self.named?, split(view, place)?);
            Some(name == other && (from..=from + width).contains(&step))
        };
        view.text(place) == view.text(self.node) || near().unwrap_or(false)
    }

    /// Whether `read` gives the bytes around the offset, when it is as wide as the text `written`.
    fn is_read_by(&self, view: &View, read: u32, written: &str) -> bool {
        let plain = written.strip_prefix("Some(").and_then(|rest| rest.strip_suffix(')'));
        let Some(width) = ascii::width(plain.unwrap_or(written)) else {
            return false;
        };
        match view.kind(read) {
            "index_expression" => {
                let [bytes, place] = view.children(read)[..] else {
                    return false;
                };
                is_bytes_of(view, bytes, self.base) && self.is_among(view, place, width)
            }
            "call_expression" if callee(view, read) == Some("get") => {
                let of_base = receiver(view, read).is_some_and(|bytes| is_bytes_of(view, bytes, self.base));
                let place = arguments(view, read).first().copied();
                let from = place.and_then(|place| match view.kind(place) {
                    "range_expression" => view.children(place).first().copied(),
                    _ => Some(place),
                });
                of_base && from.is_some_and(|from| self.is_among(view, from, width))
            }
            _ => {
                let is_element = self.element == Some(view.text(read).trim_start_matches('*'));
                is_element && self.named.is_some_and(|(_, step)| step <= width)
            }
        }
    }

    /// Whether the bytes around the offset are known to be ASCII ones when the condition comes out as `held`.
    pub fn is_settled(&self, view: &View, condition: u32, held: bool) -> bool {
        let sides = || view.field(condition, "left").zip(view.field(condition, "right"));
        let any = || {
            let parts = view.children(condition);
            parts.iter().any(|part| self.is_settled(view, *part, held))
        };
        match (view.kind(condition), view.marks(condition), held) {
            ("binary_expression", "==", true) | ("binary_expression", "!=", false) => {
                sides().is_some_and(|(left, right)| {
                    self.is_read_by(view, left, view.text(right)) || self.is_read_by(view, right, view.text(left))
                })
            }
            ("binary_expression", "&&", true) | ("binary_expression", "||", false) => any(),
            ("let_chain", _, true) | ("parenthesized_expression", _, _) => any(),
            ("unary_expression", _, _) if view.text(condition).starts_with('!') => {
                let inner = view.children(condition).last();
                inner.is_some_and(|inner| self.is_settled(view, *inner, !held))
            }
            _ => false,
        }
    }
}
