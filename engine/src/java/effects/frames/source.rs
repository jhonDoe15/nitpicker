//! ASM's `SourceInterpreter`, keeping the order ASM's sets iterate in where that order is defined. The effects
//! rules walk the producers of a value in iteration order and some of them stop at the first match, so the order
//! reaches the report. ASM holds up to two producers in a `SmallSet`, which iterates in the order the merges met
//! them, and more in a `HashSet` of nodes, whose order follows identity hash codes and differs between JVMs: for
//! those the producers are listed here in ascending node order.
use crate::java::bytecode::analysis::source::{SourceInterpreter, SourceValue};
use crate::java::bytecode::analysis::{Analysed, Interpreter, Value};
use crate::java::bytecode::code::Insn;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum Producers {
    /// ASM's `SmallSet`: at most two node indices, in ASM's order.
    Small(u8, [u32; 2]),
    /// ASM's `HashSet`: three or more node indices, ascending.
    Hashed(Arc<[u32]>),
}

impl Producers {
    pub fn list(&self) -> &[u32] {
        match self {
            Producers::Small(count, items) => &items[..usize::from(*count)],
            Producers::Hashed(items) => items,
        }
    }

    fn covers(&self, other: &Producers) -> bool {
        match self {
            Producers::Small(..) => other.list().iter().all(|index| self.list().contains(index)),
            Producers::Hashed(mine) => match other {
                Producers::Hashed(theirs) if Arc::ptr_eq(mine, theirs) => true,
                _ => holds_all(mine, other.list()),
            },
        }
    }

    fn same(&self, other: &Producers) -> bool {
        match (self, other) {
            (Producers::Hashed(mine), Producers::Hashed(theirs)) => mine == theirs,
            _ => self.list().len() == other.list().len() && self.covers(other),
        }
    }
}

fn holds_all(sorted: &[u32], wanted: &[u32]) -> bool {
    let start = wanted.first().and_then(|first| sorted.binary_search(first).ok());
    let in_one_run = start.is_some_and(|at| sorted[at..].starts_with(wanted));
    in_one_run || wanted.iter().all(|index| sorted.binary_search(index).is_ok())
}

/// ASM's `SourceValue`.
#[derive(Debug, Clone)]
pub struct Ordered {
    size: u8,
    pub producers: Producers,
}

impl PartialEq for Ordered {
    fn eq(&self, other: &Ordered) -> bool {
        self.size == other.size && self.producers.same(&other.producers)
    }
}

impl Value for Ordered {
    fn size(&self) -> u8 {
        self.size
    }
}

fn ordered(value: SourceValue) -> Ordered {
    let producers = match value.producers() {
        [] => Producers::Small(0, [0, 0]),
        [one] => Producers::Small(1, [*one, 0]),
        many => Producers::Hashed(many.into()),
    };
    Ordered {
        size: value.size,
        producers,
    }
}

fn hashed(first: &[u32], second: &[u32]) -> Producers {
    let mut all: Vec<u32> = first.iter().chain(second).copied().collect();
    all.sort_unstable();
    all.dedup();
    Producers::Hashed(all.into())
}

/// `SmallSet.union`: `None` stands for "this set itself".
fn small_union(mine: &[u32], theirs: &[u32]) -> Option<Producers> {
    let pair = |items: &[u32]| Producers::Small(items.len() as u8, [items[0], items.get(1).copied().unwrap_or(0)]);
    let equal = mine.len() == theirs.len() && theirs.iter().all(|index| mine.contains(index));
    if equal || theirs.is_empty() {
        return None;
    }
    if mine.is_empty() {
        return Some(pair(theirs));
    }
    if theirs.len() == 1 {
        if mine.len() == 1 {
            return Some(Producers::Small(2, [mine[0], theirs[0]]));
        }
        if mine.contains(&theirs[0]) {
            return None;
        }
    }
    if mine.len() == 1 && theirs.contains(&mine[0]) {
        return Some(pair(theirs));
    }
    Some(hashed(mine, theirs))
}

pub struct OrderedInterpreter;

impl Interpreter for OrderedInterpreter {
    type Value = Ordered;

    fn new_value(&mut self, kind: Option<&str>) -> Ordered {
        ordered(SourceInterpreter.new_value(kind))
    }

    fn new_operation(&mut self, at: usize, insn: &Insn) -> Analysed<Ordered> {
        SourceInterpreter.new_operation(at, insn).map(ordered)
    }

    fn copy_operation(&mut self, at: usize, _insn: &Insn, value: &Ordered) -> Analysed<Ordered> {
        Ok(Ordered {
            size: value.size,
            producers: Producers::Small(1, [at as u32, 0]),
        })
    }

    fn unary_operation(&mut self, at: usize, insn: &Insn, _value: &Ordered) -> Analysed<Ordered> {
        let value = SourceInterpreter.new_value(None);
        SourceInterpreter.unary_operation(at, insn, &value).map(ordered)
    }

    fn binary_operation(&mut self, at: usize, insn: &Insn, _first: &Ordered, _second: &Ordered) -> Analysed<Ordered> {
        let value = SourceInterpreter.new_value(None);
        SourceInterpreter
            .binary_operation(at, insn, &value, &value)
            .map(ordered)
    }

    fn ternary_operation(&mut self, at: usize, insn: &Insn, _values: [&Ordered; 3]) -> Analysed<Ordered> {
        let value = SourceInterpreter.new_value(None);
        SourceInterpreter
            .ternary_operation(at, insn, [&value, &value, &value])
            .map(ordered)
    }

    fn nary_operation(&mut self, at: usize, insn: &Insn, _values: &[Ordered]) -> Analysed<Ordered> {
        SourceInterpreter.nary_operation(at, insn, &[]).map(ordered)
    }

    /// `SourceInterpreter.merge`.
    fn merge(&mut self, first: &Ordered, second: &Ordered) -> Ordered {
        let size = first.size.min(second.size);
        if let (Producers::Small(..), Producers::Small(..)) = (&first.producers, &second.producers) {
            return match small_union(first.producers.list(), second.producers.list()) {
                None if first.size == second.size => first.clone(),
                None => Ordered {
                    size,
                    producers: first.producers.clone(),
                },
                Some(producers) => Ordered { size, producers },
            };
        }
        let producers = if first.producers.covers(&second.producers) {
            first.producers.clone()
        } else if matches!(second.producers, Producers::Hashed(_)) && second.producers.covers(&first.producers) {
            second.producers.clone()
        } else {
            hashed(first.producers.list(), second.producers.list())
        };
        Ordered { size, producers }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(items: &[u32]) -> Ordered {
        let producers = match items {
            [] => Producers::Small(0, [0, 0]),
            [one] => Producers::Small(1, [*one, 0]),
            [one, two] => Producers::Small(2, [*one, *two]),
            many => Producers::Hashed(many.into()),
        };
        Ordered { size: 1, producers }
    }

    fn merged(first: &[u32], second: &[u32]) -> Vec<u32> {
        OrderedInterpreter
            .merge(&value(first), &value(second))
            .producers
            .list()
            .to_vec()
    }

    #[test]
    fn two_producers_keep_the_order_the_merges_met_them() {
        assert_eq!(merged(&[9], &[4]), [9, 4]);
        assert_eq!(merged(&[9, 4], &[4, 9]), [9, 4]);
        assert_eq!(merged(&[9, 4], &[4]), [9, 4]);
        assert_eq!(merged(&[4], &[9, 4]), [9, 4]);
        assert_eq!(merged(&[], &[9, 4]), [9, 4]);
        assert_eq!(merged(&[9, 4], &[]), [9, 4]);
    }

    #[test]
    fn three_producers_are_listed_ascending() {
        assert_eq!(merged(&[9, 4], &[7]), [4, 7, 9]);
        assert_eq!(merged(&[9, 4], &[4, 1]), [1, 4, 9]);
        assert_eq!(merged(&[1, 4, 9], &[4]), [1, 4, 9]);
        assert_eq!(merged(&[4], &[1, 4, 9]), [1, 4, 9]);
    }

    #[test]
    fn a_merge_that_adds_nothing_to_one_side_keeps_its_list() {
        let (small, large) = (value(&[1, 4, 9]), value(&[1, 4, 7, 9]));
        for (first, second) in [(&small, &large), (&large, &small), (&large, &large)] {
            let merged = OrderedInterpreter.merge(first, second).producers;
            let (Producers::Hashed(kept), Producers::Hashed(longer)) = (&merged, &large.producers) else {
                panic!()
            };
            assert!(Arc::ptr_eq(kept, longer));
        }
    }

    #[test]
    fn equal_sets_in_another_order_are_equal_values() {
        assert_eq!(value(&[9, 4]), value(&[4, 9]));
        assert_ne!(value(&[9, 4]), value(&[4]));
    }
}
