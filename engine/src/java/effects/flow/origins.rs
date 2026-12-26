//! `flow/Origins.java`: where a value comes from, walking its producers back through loads and their stores,
//! `dup` and casts.
use super::method::{MethodFlow, Sources};
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ALOAD, CHECKCAST, DUP, ILOAD};
use rustc_hash::FxHashSet;
use std::collections::VecDeque;

const LIMIT: usize = 400;

/// A `LinkedHashSet<Integer>`: small, in insertion order.
#[derive(Debug, Default, Clone)]
pub struct Seq(Vec<u32>);

impl Seq {
    pub fn add(&mut self, item: u32) -> bool {
        let fresh = !self.0.contains(&item);
        if fresh {
            self.0.push(item);
        }
        fresh
    }

    pub fn add_all(&mut self, other: &Seq) {
        other.0.iter().for_each(|item| {
            self.add(*item);
        });
    }

    pub fn contains(&self, item: u32) -> bool {
        self.0.contains(&item)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn items(&self) -> &[u32] {
        &self.0
    }
}

/// `Origins.Identity`: the instructions a value ends at, the locals it passed through, and the parameter slots
/// among them.
#[derive(Debug, Default, Clone)]
pub struct Identity {
    pub terminals: Seq,
    pub slots: Seq,
    pub parameters: Seq,
}

impl Identity {
    /// Whether nothing is known about where the value comes from.
    pub fn is_unknown(&self) -> bool {
        self.terminals.is_empty() && self.parameters.is_empty()
    }
}

pub struct Origins<'a> {
    flow: &'a MethodFlow,
}

/// `Origins.isLoad`.
pub fn is_load(flow: &MethodFlow, index: usize) -> bool {
    flow.insn(index)
        .is_some_and(|insn| matches!(insn.operand, Operand::Var(_)) && (ILOAD..=ALOAD).contains(&insn.opcode))
}

impl<'a> Origins<'a> {
    pub fn new(flow: &'a MethodFlow) -> Origins<'a> {
        Origins { flow }
    }

    pub fn identity(&self, value: Option<Sources<'_>>) -> Identity {
        let mut found = Identity::default();
        let mut seen = FxHashSet::default();
        let mut queue: VecDeque<u32> = value.unwrap_or_default().iter().copied().collect();
        while seen.len() < LIMIT {
            let Some(index) = queue.pop_front() else { break };
            if !seen.insert(index) {
                continue;
            }
            let at = index as usize;
            if is_load(self.flow, at) {
                let slot = self.flow.var(at).unwrap_or_default();
                found.slots.add(slot);
                queue.extend(self.stored_values(at, Some((&mut found, slot))));
            } else if self.flow.is(at, CHECKCAST) || self.flow.is(at, DUP) {
                queue.extend(self.passed(at));
            } else {
                found.terminals.add(index);
            }
        }
        found
    }

    pub fn depends_on(&self, value: Option<Sources<'_>>, mut test: impl FnMut(usize) -> bool) -> bool {
        let mut seen = FxHashSet::default();
        let mut queue: VecDeque<u32> = value.unwrap_or_default().iter().copied().collect();
        while seen.len() < LIMIT {
            let Some(index) = queue.pop_front() else { break };
            if !seen.insert(index) {
                continue;
            }
            let at = index as usize;
            if test(at) {
                return true;
            }
            if is_load(self.flow, at) {
                queue.extend(self.stored_values(at, None));
            } else if self.flow.is(at, DUP) {
                queue.extend(self.passed(at));
            } else {
                self.flow
                    .operands(at)
                    .iter()
                    .for_each(|operand| queue.extend(operand.iter()));
            }
        }
        false
    }

    /// `Origins.sources`: the producers of a value.
    pub fn sources(&self, value: Option<Sources<'_>>) -> Vec<u32> {
        value.unwrap_or_default().to_vec()
    }

    /// The producers of the value on top of the stack before the node.
    fn passed(&self, index: usize) -> Vec<u32> {
        self.flow.top(index).unwrap_or_default().to_vec()
    }

    /// The values the stores that reach a load put in its local; a local nothing stored to is a parameter.
    fn stored_values(&self, index: usize, found: Option<(&mut Identity, u32)>) -> Vec<u32> {
        let Some(local) = self.flow.local(index) else {
            return Vec::new();
        };
        if let (true, Some((identity, slot))) = (local.is_empty(), found) {
            identity.parameters.add(slot);
        }
        let stores = local.iter().filter(|store| self.flow.var(**store as usize).is_some());
        stores.flat_map(|store| self.passed(*store as usize)).collect()
    }
}
