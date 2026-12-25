//! `rows/Uses.java`: the instructions that take a value, through casts, `dup` and the loads of the locals it is
//! stored in.
use crate::java::bytecode::code::opcodes::{ASTORE, CHECKCAST, DUP};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins;
use std::collections::{HashMap, HashSet, VecDeque};

pub struct Uses<'a> {
    flow: &'a MethodFlow,
    consumers: HashMap<u32, Vec<usize>>,
    loads: HashMap<u32, Vec<usize>>,
}

impl<'a> Uses<'a> {
    pub fn new(flow: &'a MethodFlow) -> Uses<'a> {
        let mut consumers: HashMap<u32, Vec<usize>> = HashMap::new();
        let mut loads: HashMap<u32, Vec<usize>> = HashMap::new();
        for index in 0..flow.len() {
            for operand in flow.operands(index) {
                operand
                    .iter()
                    .for_each(|source| consumers.entry(*source).or_default().push(index));
            }
            if origins::is_load(flow, index) {
                let stores = flow.local(index).unwrap_or_default();
                stores
                    .iter()
                    .for_each(|store| loads.entry(*store).or_default().push(index));
            }
        }
        Uses { flow, consumers, loads }
    }

    /// `Uses.of`: the instructions that take the value the producer makes, in the order they are found.
    pub fn of(&self, producer: usize) -> Vec<usize> {
        let mut found: Vec<usize> = Vec::new();
        let mut seen: HashSet<usize> = HashSet::from([producer]);
        let mut pending = VecDeque::from([producer]);
        while seen.len() < 200 {
            let Some(alias) = pending.pop_front() else { break };
            for user in self.consumers.get(&(alias as u32)).map_or(&[][..], Vec::as_slice) {
                let user = *user;
                if self.flow.is(user, CHECKCAST) || self.flow.is(user, DUP) {
                    if seen.insert(user) {
                        pending.push_back(user);
                    }
                } else if self.flow.is(user, ASTORE) {
                    for load in self.loads.get(&(user as u32)).map_or(&[][..], Vec::as_slice) {
                        if seen.insert(*load) {
                            pending.push_back(*load);
                        }
                    }
                } else if !found.contains(&user) {
                    found.push(user);
                }
            }
        }
        found
    }
}
