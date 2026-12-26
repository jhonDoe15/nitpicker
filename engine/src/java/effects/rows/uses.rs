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
                for source in operand {
                    consumers.entry(*source).or_default().push(index);
                }
            }
            if origins::is_load(flow, index) {
                let stores = flow.local(index).unwrap_or_default();
                for store in stores {
                    loads.entry(*store).or_default().push(index);
                }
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
            for user in Self::listed(&self.consumers, alias) {
                let aliases = if self.flow.is(*user, CHECKCAST) || self.flow.is(*user, DUP) {
                    std::slice::from_ref(user)
                } else if self.flow.is(*user, ASTORE) {
                    Self::listed(&self.loads, *user)
                } else {
                    if !found.contains(user) {
                        found.push(*user);
                    }
                    continue;
                };
                pending.extend(aliases.iter().copied().filter(|alias| seen.insert(*alias)));
            }
        }
        found
    }

    fn listed(places: &HashMap<u32, Vec<usize>>, at: usize) -> &[usize] {
        places.get(&(at as u32)).map_or(&[], Vec::as_slice)
    }
}
