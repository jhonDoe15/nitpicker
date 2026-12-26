use super::super::walk::owners::Owners;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{DADD, DSUB, IADD, ISUB, NEW};
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::{Program, is_abstract};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

const SUMS: &[&str] = &[
    "add",
    "subtract",
    "sum",
    "addExact",
    "subtractExact",
    "incrementExact",
    "decrementExact",
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reached {
    pub sum: bool,
    pub data: bool,
}

impl Reached {
    fn with(self, other: Reached) -> Reached {
        Reached {
            sum: self.sum || other.sum,
            data: self.data || other.data,
        }
    }
}

#[derive(Default)]
pub struct Calls {
    pub called: FxHashSet<usize>,
    reached: FxHashMap<usize, Reached>,
}

fn targets(program: &Program, call: &Member) -> Vec<usize> {
    let below = program.index.implementations(&call.owner);
    let classes = std::iter::once(&*call.owner).chain(below.iter().map(|loaded| &*loaded.class.name));
    let found = classes.filter_map(|class| program.declaration(class, &call.name, &call.desc));
    found
        .filter(|(owner, method)| !is_abstract(owner.method(*method)))
        .filter_map(|(owner, method)| program.body(&owner, method))
        .map(|body| body.id)
        .collect()
}

fn adds(flow: &MethodFlow, index: usize) -> bool {
    let Some(insn) = flow.insn(index) else { return false };
    let of_numbers = (IADD..=DADD).contains(&insn.opcode) || (ISUB..=DSUB).contains(&insn.opcode);
    of_numbers || matches!(insn.operand, Operand::Iinc { .. })
}

fn bodies_of_new_objects(program: &Program, flow: &MethodFlow) -> Vec<usize> {
    let made = (0..flow.len()).filter_map(
        |index| match flow.insn(index).map(|insn| (insn.opcode, &insn.operand)) {
            Some((NEW, Operand::Type(class))) => program.index.node(class),
            _ => None,
        },
    );
    made.flat_map(|class| program.bodies(class))
        .map(|body| body.id)
        .collect()
}

impl Calls {
    pub fn of(program: &Program, owners: &Owners) -> Calls {
        let mut calls = Calls::default();
        let mut known: FxHashMap<(Arc<str>, Arc<str>, Arc<str>), Vec<usize>> = FxHashMap::default();
        let mut callers: FxHashMap<usize, Vec<usize>> = FxHashMap::default();
        for flow in program.all().iter() {
            let uses = program.lambdas(flow);
            let references = uses.iter().filter_map(|made| made.reference.clone());
            let own = (0..flow.len()).filter_map(|index| flow.call(index).cloned());
            let mut reached = Reached {
                sum: (0..flow.len()).any(|index| adds(flow, index)),
                data: false,
            };
            for call in own.chain(references) {
                reached.sum |= SUMS.contains(&&*call.name);
                reached.data |= owners.of(&program.index, &call.owner).reads_or_stores();
                let name = (call.owner.clone(), call.name.clone(), call.desc.clone());
                let bodies = known.entry(name).or_insert_with(|| targets(program, &call));
                for body in bodies.iter().filter(|id| **id != flow.id) {
                    calls.called.insert(*body);
                    callers.entry(*body).or_default().push(flow.id);
                }
            }
            let inner = uses.iter().flat_map(|made| made.bodies.iter().map(|body| body.id));
            for body in inner.chain(bodies_of_new_objects(program, flow)) {
                callers.entry(body).or_default().push(flow.id);
            }
            calls.reached.insert(flow.id, reached);
        }
        calls.spread(&callers);
        calls
    }

    fn spread(&mut self, callers: &FxHashMap<usize, Vec<usize>>) {
        let mut open: Vec<usize> = self.reached.keys().copied().collect();
        while let Some(body) = open.pop() {
            let reached = self.reached(body);
            for caller in callers.get(&body).into_iter().flatten() {
                let before = self.reached(*caller);
                if before.with(reached) != before {
                    self.reached.insert(*caller, before.with(reached));
                    open.push(*caller);
                }
            }
        }
    }

    pub fn reached(&self, body: usize) -> Reached {
        self.reached.get(&body).copied().unwrap_or_default()
    }
}
