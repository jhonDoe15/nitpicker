//! Where an offset comes from: the search, the walk or the choice between them that found it, and how many ASCII bytes
//! stand at it.
pub mod ascii;
mod bytes;
pub mod compared;
pub mod endings;
pub mod steady;

use super::{closure_of, is_base, is_length, names};
use crate::rust::rules::support::{View, arguments, callee, declaration, holder_value, receiver};
use bytes::{Skipped, asks_each_place, byte_iterator, restores_skip, searches_memory};
use compared::is_sum;
use std::cell::Cell;
use steady::{is_changed, is_same};

const SEARCHES: &[&str] = &["find", "rfind", "match_indices", "rmatch_indices"];
const BYTE_SEARCHES: &[&str] = &["position", "rposition"];
const HANDS_ON: &[&str] = &[
    "unwrap",
    "expect",
    "ok_or",
    "ok_or_else",
    "context",
    "filter",
    "next",
    "next_back",
    "last",
    "nth",
    "rev",
    "skip",
    "take",
];
const KEEPS_ITEMS: &[&str] = &["filter", "rev", "skip", "take", "take_while", "skip_while", "peekable"];
/// Methods whose closure takes something else than an item first.
const CARRIES: &[&str] = &["fold", "rfold", "scan", "try_fold", "try_rfold"];
const DIVERGES: &[&str] = &["return_expression", "break_expression", "continue_expression"];
/// Values that are followed for one offset. Past it nothing is known about the offset.
const LIMIT: usize = 500;

fn ascii_closure(view: &View, call: u32) -> bool {
    closure_of(view, call).is_some_and(|(parameters, body)| {
        names(view, parameters)
            .last()
            .is_some_and(|element| ascii::tests(view, body, view.text(*element)))
    })
}

fn keeps_offset(view: &View, call: u32) -> bool {
    closure_of(view, call).is_some_and(|(parameters, body)| {
        names(view, parameters)
            .first()
            .is_some_and(|offset| view.text(*offset) == view.text(body))
    })
}

/// The search for where offsets into one string come from.
struct Search<'v, 'f> {
    view: &'v View<'f>,
    base: &'v str,
    /// Where the offset is used.
    used: u32,
    steps: Cell<usize>,
}

impl Search<'_, '_> {
    fn fallback(&self, other: u32, width: usize) -> Option<usize> {
        let view = self.view;
        if view.text(other) == "0" || DIVERGES.contains(&view.kind(other)) {
            return Some(width);
        }
        match view.kind(other) {
            "closure_expression" => self.fallback(view.field(other, "body")?, width),
            "macro_invocation" => {
                let name = view.text(view.field(other, "macro")?);
                matches!(name, "panic" | "unreachable").then_some(width)
            }
            _ => is_length(view, other, self.base).then_some(0),
        }
    }

    fn matched(&self, node: u32) -> Option<usize> {
        let view = self.view;
        let block = view.field(node, "body")?;
        let mut width = self.anchor(view.field(node, "value")?)?;
        let mut kept = false;
        for arm in view.children(block) {
            let (pattern, value) = (view.field(*arm, "pattern")?, view.field(*arm, "value")?);
            let guard = view.field(pattern, "condition");
            let bound = names(view, pattern).into_iter();
            let mut bound = bound.filter(|name| guard.is_none_or(|guard| !view.below(guard).contains(name)));
            if bound.any(|name| view.text(name) == view.text(value)) {
                kept = true;
            } else {
                width = width.min(self.fallback(value, width)?);
            }
        }
        kept.then_some(width)
    }

    /// The width that both branches of an `if` agree on, where one of them may be `None`.
    fn chosen(&self, node: u32) -> Option<usize> {
        let view = self.view;
        let branches = [view.field(node, "consequence")?, view.field(node, "alternative")?];
        let found = branches.into_iter().map(|branch| self.tail(branch));
        let found: Option<Vec<u32>> = found.collect();
        let mut width = None;
        for value in found?.into_iter().filter(|value| view.text(*value) != "None") {
            let other = self.anchor(value)?;
            width = Some(width.map_or(other, |width: usize| width.min(other)));
        }
        width
    }

    /// The value of a block: its last expression.
    fn tail(&self, node: u32) -> Option<u32> {
        let view = self.view;
        match view.kind(node) {
            "block" | "else_clause" => {
                let last = view.children(node).last().copied()?;
                let is_value = !matches!(view.kind(last), "expression_statement" | "let_declaration");
                is_value.then(|| self.tail(last)).flatten()
            }
            _ => Some(node),
        }
    }

    fn over_characters(&self, chain: u32) -> bool {
        let view = self.view;
        let mut at = chain;
        while view.kind(at) == "call_expression" {
            let (Some(name), Some(on)) = (callee(view, at), receiver(view, at)) else {
                return false;
            };
            if name == "char_indices" {
                return is_base(view, on, self.base);
            }
            if !KEEPS_ITEMS.contains(&name) {
                return false;
            }
            at = on;
        }
        false
    }

    fn anchor(&self, value: u32) -> Option<usize> {
        self.steps.set(self.steps.get().checked_sub(1)?);
        let view = self.view;
        match view.kind(value) {
            "parenthesized_expression" | "try_expression" => self.anchor(*view.children(value).first()?),
            "reference_expression" => self.anchor(view.field(value, "value")?),
            "match_expression" => self.matched(value),
            "if_expression" => self.chosen(value),
            "block" => self.anchor(self.tail(value)?),
            "identifier" => self.named(value),
            "call_expression" => self.called(value),
            "binary_expression" if view.marks(value) == "+" => self.put_back(value),
            _ => None,
        }
    }

    fn named(&self, name: u32) -> Option<usize> {
        let (view, text) = (self.view, self.view.text(name));
        let holder = declaration(view, name, text)?;
        let carried = || {
            let call = view
                .parent(holder)
                .and_then(|closure| view.parent(closure))
                .and_then(|list| view.parent(list));
            call.and_then(|call| callee(view, call))
                .is_some_and(|method| CARRIES.contains(&method))
        };
        if (view.kind(holder) == "closure_parameters" && carried()) || is_changed(view, name, text) {
            return None;
        }
        self.anchor(holder_value(view, holder)?)
    }

    /// `from + at`, where `at` was found in `base[from..]`.
    fn put_back(&self, sum: u32) -> Option<usize> {
        let view = self.view;
        let (left, right) = (view.field(sum, "left")?, view.field(sum, "right")?);
        [(left, right), (right, left)].into_iter().find_map(|(from, at)| {
            if !is_sum(view, from) {
                return None;
            }
            let base = format!("{}[{}..]", self.base, view.text(from));
            let steps = Cell::new(self.steps.get().checked_sub(1)?);
            let rest = Search {
                view,
                base: &base,
                used: sum,
                steps,
            };
            let found = rest.anchor(at);
            self.steps.set(rest.steps.get());
            found.filter(|_| is_same(view, self.base, sum, self.used))
        })
    }

    /// The width that a call finds in `base` itself, which has to be the same string where the offset is used.
    fn searched(&self, call: u32) -> Option<usize> {
        let (view, base) = (self.view, self.base);
        if let Some(width) = searches_memory(view, call, base) {
            return Some(width);
        }
        let (name, on) = (callee(view, call)?, receiver(view, call)?);
        let first = || arguments(view, call).first().copied();
        match name {
            "char_indices" => is_base(view, on, base).then_some(0),
            "filter" | "find" | "rfind" if self.over_characters(on) => Some(usize::from(ascii_closure(view, call))),
            "filter" | "find" | "rfind" if asks_each_place(view, call, on, base) => Some(1),
            _ if SEARCHES.contains(&name) && is_base(view, on, base) => {
                let written = ascii::width(view.text(first()?));
                Some(written.unwrap_or(usize::from(ascii_closure(view, call))))
            }
            _ if BYTE_SEARCHES.contains(&name) => {
                let found = byte_iterator(view, on, base)? == Skipped::No && ascii_closure(view, call);
                found.then_some(1)
            }
            _ => None,
        }
    }

    fn called(&self, call: u32) -> Option<usize> {
        let view = self.view;
        if let Some(width) = self.searched(call) {
            return is_same(view, self.base, call, self.used).then_some(width);
        }
        let first = || arguments(view, call).first().copied();
        if view
            .field(call, "function")
            .is_some_and(|function| view.text(function) == "Some")
        {
            return self.anchor(first()?);
        }
        let (name, on) = (callee(view, call)?, receiver(view, call)?);
        match name {
            "map" => self.mapped(call, on),
            "map_or" | "map_or_else" => self.fallback(first()?, self.mapped(call, on)?),
            "and_then" => self.anchor(closure_of(view, call)?.1),
            "or" => Some(self.anchor(on)?.min(self.anchor(first()?)?)),
            "or_else" => Some(self.anchor(on)?.min(self.anchor(view.field(first()?, "body")?)?)),
            "unwrap_or" | "unwrap_or_else" => self.fallback(first()?, self.anchor(on)?),
            "unwrap_or_default" => self.anchor(on),
            _ if HANDS_ON.contains(&name) => self.anchor(on),
            _ => None,
        }
    }

    fn mapped(&self, map: u32, on: u32) -> Option<usize> {
        let found = rebased(self.view, map, on, self.base);
        if let Some(width) = found.filter(|_| is_same(self.view, self.base, on, self.used)) {
            return Some(width);
        }
        if keeps_offset(self.view, map) {
            return self.anchor(on);
        }
        let is_restored = restores_skip(self.view, map, on, self.base);
        (is_restored && is_same(self.view, self.base, on, self.used)).then_some(1)
    }
}

/// How many ASCII bytes of `base` stand at the offset that a value gives, or nothing where it may be no boundary.
pub fn anchor(view: &View, value: u32, base: &str) -> Option<usize> {
    let (used, steps) = (value, Cell::new(LIMIT));
    Search {
        view,
        base,
        used,
        steps,
    }
    .anchor(value)
}

pub fn of_name(view: &View, name: u32, base: &str) -> Option<usize> {
    let (used, steps) = (name, Cell::new(LIMIT));
    Search {
        view,
        base,
        used,
        steps,
    }
    .named(name)
}

fn rebased(view: &View, map: u32, search: u32, base: &str) -> Option<usize> {
    let searches = view.kind(search) == "call_expression" && SEARCHES.contains(&callee(view, search)?);
    let searched = view
        .text(receiver(view, search).filter(|_| searches)?)
        .trim_start_matches('&');
    let from = searched.strip_prefix(base)?.strip_prefix('[')?.strip_suffix("..]")?;
    let (parameters, body) = closure_of(view, map)?;
    let found = view.text(*names(view, parameters).first()?);
    let body = view.text(body);
    let restored = body == format!("{from} + {found}") || body == format!("{found} + {from}");
    let pattern = *arguments(view, search).first()?;
    restored.then(|| ascii::width(view.text(pattern)).unwrap_or(0))
}
