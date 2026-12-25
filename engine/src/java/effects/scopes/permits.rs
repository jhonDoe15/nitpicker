//! `scopes/Permits.java`: whether a semaphore has one permit, from where it is made or the field it is kept in.
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ICONST_0, ICONST_5, ICONST_M1, NEW, PUTFIELD, PUTSTATIC};
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use std::cell::RefCell;
use std::collections::HashMap;

pub(super) struct Permits<'a> {
    program: &'a Program,
    counts: RefCell<HashMap<String, Option<i32>>>,
}

/// `Permits.constant`: the first int constant the value comes from.
fn constant(flow: &MethodFlow, value: Option<Sources<'_>>) -> Option<i32> {
    let value = value?;
    for source in Origins::new(flow).identity(Some(value)).terminals.items() {
        let Some(insn) = flow.insn(*source as usize) else {
            continue;
        };
        if (ICONST_M1..=ICONST_5).contains(&insn.opcode) {
            return Some(i32::from(insn.opcode) - i32::from(ICONST_0));
        }
        match &insn.operand {
            Operand::Int(number) => return Some(*number),
            Operand::Ldc(Const::Int(number)) => return Some(*number),
            _ => {}
        }
    }
    None
}

/// `Permits.created`: the permits of a semaphore made at the node.
fn created(flow: &MethodFlow, index: usize) -> Option<i32> {
    if flow
        .call(index)
        .is_some_and(|call| &*call.owner == "kotlinx/coroutines/sync/SemaphoreKt")
    {
        return constant(flow, flow.argument(index, 0));
    }
    let insn = flow.insn(index)?;
    let made = matches!(&insn.operand, Operand::Type(desc) if &**desc == "java/util/concurrent/Semaphore");
    if insn.opcode != NEW || !made {
        return None;
    }
    let init = |call: &Member| &*call.name == "<init>" && &*call.owner == "java/util/concurrent/Semaphore";
    let at = (index + 1..flow.len()).find(|at| flow.call(*at).is_some_and(|call| init(call)))?;
    constant(flow, flow.argument(at, 0))
}

impl<'a> Permits<'a> {
    pub(super) fn new(program: &'a Program) -> Permits<'a> {
        Permits {
            program,
            counts: RefCell::default(),
        }
    }

    pub(super) fn single(&self, flow: &MethodFlow, acquire: usize) -> bool {
        for terminal in Origins::new(flow).identity(flow.receiver(acquire)).terminals.items() {
            let at = *terminal as usize;
            let count = match flow.field(at) {
                Some(field) => self.field_permits(field),
                None => created(flow, at),
            };
            if let Some(count) = count {
                return count == 1;
            }
        }
        false
    }

    /// The permits of the semaphore last stored in a field anywhere in the module.
    fn field_permits(&self, field: &Member) -> Option<i32> {
        let key = format!("{}.{}", field.owner, field.name);
        if let Some(known) = self.counts.borrow().get(&key) {
            return *known;
        }
        let mut count = None;
        for flow in self.program.all().iter() {
            for index in 0..flow.len() {
                if !flow.analyzed() {
                    break;
                }
                let put = flow
                    .field(index)
                    .filter(|_| flow.is(index, PUTFIELD) || flow.is(index, PUTSTATIC));
                if !put.is_some_and(|put| put.name == field.name && put.owner == field.owner) {
                    continue;
                }
                let operands = flow.operands(index);
                let Some(stored) = operands.last() else { continue };
                for source in Origins::new(flow).identity(Some(stored)).terminals.items() {
                    if let Some(found) = created(flow, *source as usize) {
                        count = Some(found);
                    }
                }
            }
        }
        self.counts.borrow_mut().insert(key, count);
        count
    }
}
