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

/// Whether an expression only adds up names and numbers.
pub fn is_sum(view: &View, node: u32) -> bool {
    match view.kind(node) {
        "identifier" | "integer_literal" => true,
        "binary_expression" if view.marks(node) == "+" => view.children(node).iter().all(|side| is_sum(view, *side)),
        _ => false,
    }
}

impl Offset<'_> {
    /// Whether the offset stands at one of the ends of the `width` ASCII bytes from `place` on, or between them.
    fn is_among(&self, view: &View, place: u32, width: usize) -> bool {
        let Some((name, step)) = self.named else {
            return view.text(place) == view.text(self.node) && is_sum(view, place);
        };
        split(view, place).is_some_and(|(other, from)| {
            name == other && step.checked_sub(from).is_some_and(|further| further <= width)
        })
    }

    /// Whether `read` gives the bytes around the offset, when it is as wide as the literal or pattern `written`.
    pub fn is_read_by(&self, view: &View, read: u32, written: &str) -> bool {
        let Some(width) = ascii::matched_width(written) else {
            return false;
        };
        match view.kind(read) {
            "index_expression" => {
                let [bytes, place] = view.children(read)[..] else {
                    return false;
                };
                self.is_among(view, place, width) && is_bytes_of(view, bytes, self.base)
            }
            "call_expression" if callee(view, read) == Some("copied") => {
                receiver(view, read).is_some_and(|on| self.is_read_by(view, on, written))
            }
            "call_expression" if callee(view, read) == Some("get") => {
                let place = arguments(view, read).first().copied();
                let from = place.and_then(|place| match view.kind(place) {
                    "range_expression" if view.text(place).starts_with("..") => None,
                    "range_expression" => view.children(place).first().copied(),
                    _ => Some(place),
                });
                from.is_some_and(|from| self.is_among(view, from, width))
                    && receiver(view, read).is_some_and(|bytes| is_bytes_of(view, bytes, self.base))
            }
            _ => {
                let is_element = self.element == Some(view.text(read).trim_start_matches('*'));
                is_element && self.named.is_some_and(|(_, step)| step <= width)
            }
        }
    }

    /// Whether `matches!(read, written)` reads the bytes around the offset.
    fn is_in_macro(&self, view: &View, call: u32) -> bool {
        let inner = view
            .text(call)
            .strip_prefix("matches!(")
            .and_then(|rest| rest.strip_suffix(')'));
        let parts = inner.map(|inner| ascii::split(inner, ',')).unwrap_or_default();
        let [read, written] = parts[..] else {
            return false;
        };
        let mut nodes = view.below(call).filter(|node| view.text(*node) == read);
        nodes.any(|node| self.is_read_by(view, node, written))
    }

    /// Whether the bytes around the offset are known to be ASCII ones when the condition comes out as `held`.
    pub fn is_settled(&self, view: &View, condition: u32, held: bool) -> bool {
        let pair = |left: &str, right: &str| view.field(condition, left).zip(view.field(condition, right));
        let side = |part: &u32| self.is_settled(view, *part, held);
        let parts = view.children(condition);
        match (view.kind(condition), view.marks(condition), held) {
            ("binary_expression", "==", true) | ("binary_expression", "!=", false) => pair("left", "right")
                .is_some_and(|(left, right)| {
                    self.is_read_by(view, left, view.text(right)) || self.is_read_by(view, right, view.text(left))
                }),
            ("let_condition", _, true) => pair("value", "pattern")
                .is_some_and(|(value, pattern)| self.is_read_by(view, value, view.text(pattern))),
            ("call_expression", _, true) => {
                let asks = callee(view, condition).is_some_and(|name| name.starts_with("is_ascii"));
                let read = receiver(view, condition).filter(|_| asks);
                read.is_some_and(|read| self.is_read_by(view, read, "b'a'"))
            }
            ("macro_invocation", _, true) => self.is_in_macro(view, condition),
            ("binary_expression", "&&", true) | ("binary_expression", "||", false) => parts.iter().any(side),
            ("binary_expression", "&&", false) | ("binary_expression", "||", true) => parts.iter().all(side),
            ("let_chain", _, true) | ("parenthesized_expression", _, _) => parts.iter().any(side),
            ("unary_expression", _, _) if view.text(condition).starts_with('!') => {
                parts.last().is_some_and(|inner| self.is_settled(view, *inner, !held))
            }
            _ => false,
        }
    }
}
