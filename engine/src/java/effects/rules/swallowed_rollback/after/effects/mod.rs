//! What a failure leaves behind: what its handler stores and changes, and what is left undone because the rest of
//! the `try` did not run.
mod changed;

use super::super::failures::exceptions;
use super::values::{Locals, onward};
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::opcodes::{GETFIELD, GETSTATIC, GOTO, IFEQ, IFLE, NEW};
use crate::java::bytecode::code::{Operand, TryCatch};
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::{self, Origins};
use crate::java::effects::flow::program::Program;
use crate::java::effects::flow::reach;
use changed::changes;
pub use changed::{Changed, Key, field, keys, state};
use std::collections::HashSet;

#[derive(Default)]
pub struct Effects {
    /// The nodes whose values exist because of the failure.
    nodes: Vec<bool>,
    /// The nodes that did not run because of it.
    skipped: Vec<bool>,
    pub changed: Changed,
    undone: HashSet<Key>,
    /// The objects the handler puts the exception into.
    told: HashSet<Key>,
}

/// Whether the call can keep what it is given, as `errors.add(e)` and `first.addSuppressed(e)` do.
fn keeps(call: &Member) -> bool {
    call.owner.starts_with("java/util/") || &*call.name == "addSuppressed"
}

/// The collections and exceptions, those in fields left out, that the nodes put an exception into.
fn told(program: &Program, flow: &MethodFlow, nodes: &[bool]) -> HashSet<Key> {
    let calls = (0..flow.len()).filter(|at| nodes[*at] && flow.call(*at).is_some_and(|call| keeps(call)));
    let telling = calls.filter(|at| {
        flow.operands(*at)
            .iter()
            .any(|one| exceptions::is_one(program, flow, Some(one)))
    });
    let taken = |at: usize| {
        flow.operands(at)
            .iter()
            .flat_map(|one| keys(program, flow, Some(one)))
            .collect::<Vec<_>>()
    };
    telling
        .flat_map(taken)
        .filter(|key| matches!(key, Key::Node(_) | Key::Parameter(1..)))
        .collect()
}

fn blocks(flow: &MethodFlow) -> &[TryCatch] {
    flow.def().code.as_ref().map_or(&[], |code| &code.try_catch[..])
}

/// The nodes that run after `start`, in the same round of a loop.
fn round(flow: &MethodFlow, start: usize) -> Vec<bool> {
    let mut found = vec![false; flow.len()];
    let mut stack = vec![start];
    while let Some(at) = stack.pop() {
        if at < flow.len() && !std::mem::replace(&mut found[at], true) {
            stack.extend(onward(flow, at).into_iter().filter(|to| *to > at));
        }
    }
    found
}

/// Whether the node counts the rounds of a loop around it, which the loop tests whether anything failed or not.
fn steps_loop(flow: &MethodFlow, at: usize) -> bool {
    let Some(Operand::Iinc { var, .. }) = flow.insn(at).map(|insn| &insn.operand) else {
        return false;
    };
    let mut back = (at..flow.len()).filter_map(|from| flow.jump(from).filter(|to| *to <= at).map(|to| (to, from)));
    back.any(|(head, end)| {
        let test = (head..end).find(|node| flow.jump(*node).is_some_and(|_| !flow.is(*node, GOTO)));
        test.is_some_and(|test| (head..test).any(|node| flow.var(node) == Some(u32::from(*var))))
    })
}

impl Effects {
    /// What only runs once the handler at the node has taken a failure of the call at `at`, and what that changes.
    pub fn of_handler(program: &Program, flow: &MethodFlow, at: usize, handler: usize) -> Effects {
        let along = round(flow, handler);
        let entry = |block: &TryCatch| block.handler as usize == handler && block.kind.is_some();
        let plain = reach::handled_only(flow);
        let mut nodes = vec![false; flow.len()];
        if blocks(flow).iter().any(entry) {
            for (index, node) in nodes.iter_mut().enumerate() {
                *node = along[index] && plain[index] && !steps_loop(flow, index);
            }
        }
        let rest = round(flow, at + 1);
        let skipped: Vec<bool> = (0..flow.len())
            .map(|index| rest[index] && !along[index] && !steps_loop(flow, index))
            .collect();
        let (changed, undone) = (changes(program, flow, &nodes), changes(program, flow, &skipped).keys);
        let told = told(program, flow, &nodes);
        Effects {
            nodes,
            skipped,
            changed,
            undone,
            told,
        }
    }

    /// What another call left in the fields of the object whose method this is.
    pub fn of_object(flow: &MethodFlow, changed: Changed) -> Effects {
        let none = || vec![false; flow.len()];
        Effects {
            nodes: none(),
            skipped: none(),
            changed,
            ..Effects::default()
        }
    }

    /// What a call leaves behind that returned after a failure inside.
    pub fn of_call(flow: &MethodFlow, at: usize, changed: Changed) -> Effects {
        let nodes = (0..flow.len()).map(|node| node == at).collect();
        Effects {
            nodes,
            skipped: vec![false; flow.len()],
            changed,
            ..Effects::default()
        }
    }

    /// What the handler changes apart from this call of its own.
    pub fn changed_without(&self, program: &Program, flow: &MethodFlow, at: usize) -> Changed {
        let mut nodes = self.nodes.clone();
        nodes[at] = false;
        changes(program, flow, &nodes)
    }

    /// The state that the handler changes in the object of the call, when the object is in a field.
    pub fn state_of(&self, program: &Program, flow: &MethodFlow, at: usize) -> Vec<Key> {
        let of = |node: usize| {
            let fields = keys(program, flow, flow.receiver(node)).into_iter();
            fields.filter(|key| matches!(key, Key::Field(_))).collect::<Vec<_>>()
        };
        let own = of(at);
        let others = (0..flow.len()).filter(|node| *node != at && self.nodes[*node] && flow.call(*node).is_some());
        let same = others.filter(|node| !own.is_empty() && of(*node).iter().any(|key| own.contains(key)));
        same.flat_map(|node| state(program, flow, node)).collect()
    }

    /// Whether the handler makes the value with a call or a `new`, or names a text or a constant such as that of an
    /// `enum`.
    pub fn makes(&self, flow: &MethodFlow, value: Sources<'_>) -> bool {
        let identity = Origins::new(flow).identity(Some(value));
        let text = |at: usize| {
            matches!(
                flow.insn(at).map(|insn| &insn.operand),
                Some(Operand::Ldc(Const::Text(_)))
            )
        };
        let made = |at: usize| {
            self.nodes[at] && (flow.call(at).is_some() || flow.is(at, NEW) || flow.is(at, GETSTATIC) || text(at))
        };
        identity.terminals.items().iter().any(|at| made(*at as usize))
    }

    /// Whether the node only runs because of the failure.
    pub fn holds(&self, at: usize) -> bool {
        self.nodes[at]
    }

    /// Whether the call at the node takes the exception, or an object the handler put it into.
    pub fn hands_over(&self, program: &Program, flow: &MethodFlow, at: usize) -> bool {
        let known = |one| keys(program, flow, Some(one)).iter().any(|key| self.told.contains(key));
        flow.operands(at)
            .iter()
            .any(|one| known(one) || exceptions::is_one(program, flow, Some(one)))
    }

    /// Whether a value the node takes shows the failure. A count of what went well does not when it is only tested
    /// against zero.
    pub fn show_at(&self, program: &Program, flow: &MethodFlow, at: usize) -> bool {
        let counts = (i32::from(IFEQ)..=i32::from(IFLE)).contains(&flow.opcode(at));
        let test = flow.jump(at).is_some() || matches!(flow.insn(at).map(|i| &i.operand), Some(Operand::Switch(_)));
        let holds = |key: Key| {
            self.changed.keys.contains(&key)
                || (test && self.changed.fields.contains(&key))
                || (test && !counts && self.undone.contains(&key))
        };
        let stored = |store: usize| {
            self.nodes[store] || (self.skipped[store] && !(counts && flow.insn(store).is_some_and(counted)))
        };
        let shows = |node: usize| {
            if self.nodes[node] || holds(Key::Node(node as u32)) {
                return true;
            }
            if flow.field(node).is_some_and(|field| holds(self::field(program, field))) {
                return true;
            }
            if origins::is_load(flow, node) {
                let stores = flow.local(node).unwrap_or_default();
                let parameter = flow.var(node).filter(|_| stores.is_empty());
                return stores.iter().any(|store| stored(*store as usize))
                    || parameter.is_some_and(|slot| holds(Key::Parameter(slot)));
            }
            test && flow.call(node).is_some() && own_reads(program, flow, node).into_iter().any(holds)
        };
        let origins = Origins::new(flow);
        flow.operands(at)
            .iter()
            .any(|operand| origins.depends_on(Some(operand), shows))
    }
}

fn counted(insn: &crate::java::bytecode::code::Insn) -> bool {
    matches!(insn.operand, Operand::Iinc { .. })
}

/// The fields that a small method of the same object reads, as a getter does.
fn own_reads(program: &Program, flow: &MethodFlow, at: usize) -> Vec<Key> {
    let own = Origins::new(flow).identity(flow.receiver(at)).parameters.contains(0);
    let Some(call) = flow.call(at).filter(|_| own && flow.def().access & ACC_STATIC == 0) else {
        return Vec::new();
    };
    let Some((owner, method)) = program.declaration(&call.owner, &call.name, &call.desc) else {
        return Vec::new();
    };
    let body = program.flow(&owner, method);
    let reads = (0..body.len()).filter(|at| body.len() < 40 && body.is(*at, GETFIELD));
    reads
        .filter_map(|at| body.field(at).map(|one| field(program, one)))
        .collect()
}

/// The locals on the way into a handler: those before the call that failed.
pub fn into_handler(before: &[Option<Locals>], at: usize) -> Locals {
    before.get(at).cloned().flatten().unwrap_or_default()
}
