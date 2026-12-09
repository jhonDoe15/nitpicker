//! `memo/Memo.java`: code that runs once and keeps its result. A branch that fills a static field when the field
//! is still empty is "guarded", and a function given to `computeIfAbsent` on a static map with a constant key runs
//! "once"; calls in either are not calls the surrounding code repeats.
use super::flow::lambdas::Use;
use super::flow::method::{MethodFlow, Sources};
use super::flow::origins::Origins;
use super::flow::program::Program;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::*;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::index::ACC_FINAL;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub struct Memo<'a> {
    program: &'a Program,
    branches: RefCell<HashMap<usize, Rc<Vec<(usize, usize)>>>>,
}

fn tests_zero(opcode: i32) -> bool {
    [IFNULL, IFNONNULL, IFEQ, IFNE].iter().any(|test| i32::from(*test) == opcode)
}

fn returns(opcode: i32) -> bool {
    (i32::from(IRETURN)..=i32::from(RETURN)).contains(&opcode)
}

/// Whether the branch at `index` to `target` only tests the field: nothing else jumps to where the filled case
/// goes on, or the empty case ends before `target`.
fn pure(flow: &MethodFlow, index: usize, target: usize, skips_when_set: bool) -> bool {
    if skips_when_set {
        let joins = |at: usize| flow.jump(at) == Some(target) && !flow.is(at, GOTO);
        return !(index + 1..target).any(joins);
    }
    let before = (0..target).rev().find(|at| flow.opcode(*at) >= 0).map_or(-1, |at| flow.opcode(at));
    before == i32::from(GOTO) || before == i32::from(ATHROW) || returns(before)
}

/// The nodes that run only while the field is empty, when they end by filling it.
fn branch(flow: &MethodFlow, index: usize, target: usize, field: &Member) -> Option<(usize, usize)> {
    let skips_when_set = flow.is(index, IFNONNULL) || flow.is(index, IFNE);
    if !pure(flow, index, target, skips_when_set) {
        return None;
    }
    let (from, to) = if skips_when_set { (index + 1, target - 1) } else { (target, flow.len() - 1) };
    let fills = |at: &usize| {
        flow.is(*at, PUTSTATIC)
            && flow.field(*at).is_some_and(|write| write.owner == field.owner && write.name == field.name)
    };
    let last = (from..=to).filter(fills).last()?;
    Some((from, if skips_when_set { to } else { last }))
}

impl<'a> Memo<'a> {
    pub fn new(program: &'a Program) -> Memo<'a> {
        Memo { program, branches: RefCell::default() }
    }

    pub fn guarded(&self, flow: &MethodFlow, index: usize) -> bool {
        let known = self.branches.borrow().get(&flow.id).cloned();
        let ranges = known.unwrap_or_else(|| {
            let found = Rc::new(self.find(flow));
            self.branches.borrow_mut().insert(flow.id, found.clone());
            found
        });
        ranges.iter().any(|(from, to)| index >= *from && index <= *to)
    }

    pub fn once(&self, flow: &MethodFlow, lambda: &Use) -> bool {
        let Some(consumer) = lambda.consumer.filter(|_| lambda.argument == 1 && flow.analyzed()) else { return false };
        let Some(call) = flow.call(consumer) else { return false };
        if &*call.name != "computeIfAbsent" || !self.program.index.is_subtype(&call.owner, "java/util/Map") {
            return false;
        }
        let origins = Origins::new(flow);
        self.all(&origins, flow.receiver(consumer), flow, false)
            && self.all(&origins, flow.argument(consumer, 0), flow, true)
    }

    /// Whether the value can only be a static field (a final one when `constant`) or, when `constant`, a literal.
    fn all(&self, origins: &Origins<'_>, value: Option<Sources<'_>>, flow: &MethodFlow, constant: bool) -> bool {
        if value.is_none() {
            return false;
        }
        let identity = origins.identity(value);
        if identity.terminals.is_empty() || !identity.parameters.is_empty() {
            return false;
        }
        let fixed = |terminal: &u32| {
            let at = *terminal as usize;
            let literal = flow.insn(at).is_some_and(|insn| {
                matches!(insn.operand, Operand::Ldc(_)) || (ICONST_M1..=SIPUSH).contains(&insn.opcode)
            });
            let field =
                flow.is(at, GETSTATIC) && (!constant || flow.field(at).is_some_and(|field| self.final_field(field)));
            field || (constant && literal)
        };
        identity.terminals.items().iter().all(fixed)
    }

    fn final_field(&self, access: &Member) -> bool {
        let Some(owner) = self.program.index.node(&access.owner) else { return false };
        owner
            .class
            .fields
            .iter()
            .find(|field| field.name == access.name)
            .is_some_and(|field| field.access & ACC_FINAL != 0)
    }

    fn find(&self, flow: &MethodFlow) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        if !flow.analyzed() {
            return found;
        }
        let origins = Origins::new(flow);
        for index in 0..flow.len() {
            let Some(target) = flow.jump(index).filter(|_| tests_zero(flow.opcode(index))) else { continue };
            let operands = flow.operands(index);
            let Some(tested) = operands.first() else { continue };
            for terminal in origins.identity(Some(tested)).terminals.items() {
                let read =
                    flow.field(*terminal as usize).filter(|_| target > index && flow.is(*terminal as usize, GETSTATIC));
                found.extend(read.and_then(|field| branch(flow, index, target, field)));
            }
        }
        found
    }
}
