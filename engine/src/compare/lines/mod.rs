//! Which base line a head line was, by the hunks of the change and the lines it carried over.
pub mod touched;

use super::request::Changed;
use std::collections::HashMap;

#[derive(Default)]
pub struct LineMap {
    hunks: Vec<(i64, i64, i64, i64)>,
    head_to_base: HashMap<i64, i64>,
    base_to_head: HashMap<i64, i64>,
}

#[derive(Clone, Copy)]
pub enum Side {
    Base,
    Head,
}

impl LineMap {
    pub fn of(changed: Option<&Changed>) -> LineMap {
        let Some(changed) = changed else { return LineMap::default() };
        LineMap {
            hunks: changed.hunks.clone().unwrap_or_default(),
            head_to_base: changed.carried.iter().copied().collect(),
            base_to_head: changed.carried.iter().rev().map(|(head, base)| (*base, *head)).collect(),
        }
    }

    /// The hunk's start and length on `side`, then on the other side.
    fn spans(&self, side: Side) -> impl Iterator<Item = (i64, i64, i64, i64)> {
        self.hunks.iter().map(move |&(base, base_count, head, head_count)| match side {
            Side::Base => (base, base_count, head, head_count),
            Side::Head => (head, head_count, base, base_count),
        })
    }

    fn shift_before(&self, line: i64, side: Side) -> i64 {
        (self.spans(side))
            .filter(|(start, count, ..)| start + (*count).max(1) - 1 < line)
            .map(|(_, count, _, other)| other - count)
            .sum()
    }

    pub fn base_line_of(&self, line: i64) -> Option<i64> {
        if let Some(base) = self.head_to_base.get(&line) {
            return Some(*base);
        }
        self.is_outside_hunks(line, Side::Head).then(|| line + self.shift_before(line, Side::Head))
    }

    pub fn head_line_of(&self, line: i64) -> i64 {
        if let Some(head) = self.base_to_head.get(&line) {
            return *head;
        }
        (self.spans(Side::Base))
            .find(|(start, count, ..)| *count > 0 && *start <= line && line < start + count)
            .map_or_else(|| line + self.shift_before(line, Side::Base), |(_, _, head, _)| head)
    }

    pub fn is_outside_hunks(&self, line: i64, side: Side) -> bool {
        !(self.spans(side)).any(|(start, count, ..)| count > 0 && start <= line && line < start + count)
    }
}
