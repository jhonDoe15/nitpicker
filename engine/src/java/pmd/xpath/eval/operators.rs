//! Operators on values that are worked out already.
use super::super::parse::{Cmp, Math, Order, Sets};
use super::super::value::{Item, Seq};
use super::Machine;
use std::collections::HashSet;
use std::sync::Arc;

/// Whole number arithmetic: nothing when the result is out of range or, for `div`, no whole number.
fn whole_math(op: Math, left: i64, right: i64) -> Option<i64> {
    match op {
        Math::Add => left.checked_add(right),
        Math::Sub => left.checked_sub(right),
        Math::Mul => left.checked_mul(right),
        Math::WholeDiv => left.checked_div(right),
        Math::Rest => left.checked_rem(right),
        Math::Div => (left % right == 0).then(|| left / right),
    }
}

fn real_math(op: Math, left: f64, right: f64) -> Item {
    match op {
        Math::Add => Item::Real(left + right),
        Math::Sub => Item::Real(left - right),
        Math::Mul => Item::Real(left * right),
        Math::Div => Item::Real(left / right),
        Math::WholeDiv => Item::Whole((left / right).trunc() as i64),
        Math::Rest => Item::Real(left % right),
    }
}

fn is_same_node(left: &Item, right: &Item) -> bool {
    match (left, right) {
        (Item::Xml(a), Item::Xml(b)) => Arc::ptr_eq(a, b),
        (Item::Doc, Item::Doc) => true,
        (Item::Node(_) | Item::Attr(..), Item::Node(_) | Item::Attr(..)) => left.rank() == right.rank(),
        _ => false,
    }
}

/// Compares two nodes: whether they are one node, or which one comes first.
pub fn nodes(order: Order, left: &Seq, right: &Seq) -> Seq {
    let (Some(left), Some(right)) = (left.items().first(), right.items().first()) else {
        return Seq::Empty;
    };
    Seq::flag(match order {
        Order::Same => is_same_node(left, right),
        Order::Before => left.rank() < right.rank(),
        Order::After => left.rank() > right.rank(),
    })
}

/// The nodes of two sequences together, in both, or in the first one only; in document order, each once.
pub fn sets(op: Sets, left: Seq, right: Seq) -> Seq {
    let mut all = left.into_vec();
    if op == Sets::Union {
        all.extend(right.into_vec());
    } else {
        let other: HashSet<(u32, u8, &'static str)> = right.items().iter().map(Item::rank).collect();
        all.retain(|item| other.contains(&item.rank()) == (op == Sets::Intersect));
    }
    all.sort_by_key(Item::rank);
    all.dedup_by_key(|item| item.rank());
    Seq::from(all)
}

impl Machine<'_, '_> {
    pub fn math(&self, op: Math, left: &Seq, right: &Seq) -> Seq {
        let (left, right) = (self.atoms(left), self.atoms(right));
        if left.len() > 1 || right.len() > 1 {
            return self.fail(|| "arithmetic on a sequence of several values".to_string());
        }
        let (Some(left), Some(right)) = (left.first(), right.first()) else {
            return Seq::Empty;
        };
        let is_no_number = |item: &Item| matches!(item, Item::Text(_) | Item::Flag(_));
        if is_no_number(left) || is_no_number(right) {
            return self.fail(|| "arithmetic on a value that is no number".to_string());
        }
        if let (Item::Whole(a), Item::Whole(b)) = (left, right) {
            if op == Math::Div && *b == 0 {
                return self.fail(|| "whole number division by zero".to_string());
            }
            if let Some(whole) = whole_math(op, *a, *b) {
                return Seq::whole(whole);
            }
            if op != Math::Div {
                return self.fail(|| "whole number arithmetic went out of range".to_string());
            }
        }
        Seq::One(real_math(op, self.number_of(left), self.number_of(right)))
    }

    pub fn negate(&self, value: &Seq) -> Seq {
        match self.atoms(value).first() {
            Some(Item::Whole(whole)) => Seq::whole(-whole),
            Some(other) => Seq::One(Item::Real(-self.number_of(other))),
            None => Seq::Empty,
        }
    }

    /// Compares two single values, as `eq` and `lt` do.
    pub fn single(&self, cmp: Cmp, left: &Seq, right: &Seq) -> Seq {
        let (left, right) = (self.atoms(left), self.atoms(right));
        if left.len() > 1 || right.len() > 1 {
            return self.fail(|| "a value comparison of a sequence of several values".to_string());
        }
        match (left.first(), right.first()) {
            (Some(a), Some(b)) => Seq::flag(self.holds(cmp, a, b)),
            _ => Seq::Empty,
        }
    }

    /// The whole numbers from one to the other.
    pub fn range(&self, left: &Seq, right: &Seq) -> Seq {
        match (self.atoms(left).first(), self.atoms(right).first()) {
            (Some(from), Some(to)) => {
                let (from, to) = (self.number_of(from) as i64, self.number_of(to) as i64);
                Seq::from((from..=to).map(Item::Whole).collect())
            }
            _ => Seq::Empty,
        }
    }
}
