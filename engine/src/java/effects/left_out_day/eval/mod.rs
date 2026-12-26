pub mod callers;
pub mod calls;
pub mod fields;
pub mod names;
mod times;

use super::exprs::{Expr, Exprs, Id, NOTHING, Place, UNKNOWN};
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{
    ACONST_NULL, ARETURN, CHECKCAST, DREM, DUP, GETFIELD, GETSTATIC, I2L, IADD, ICONST_0, ICONST_5, ICONST_M1, L2I,
    LCONST_0, LCONST_1, LRETURN, NEW, NEWARRAY,
};
use crate::java::bytecode::pool::Const;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::is_load;
use crate::java::effects::flow::program::Program;
use crate::java::effects::flow::reach;
use callers::Callers;
use fields::Writes;
use rustc_hash::FxHashMap;
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

const DEEPEST: usize = 120;

pub struct Eval<'a> {
    pub program: &'a Program,
    pub exprs: Exprs,
    pub flows: Vec<Rc<MethodFlow>>,
    nodes: RefCell<FxHashMap<(usize, usize), Id>>,
    returned: RefCell<FxHashMap<usize, Id>>,
    given: RefCell<FxHashMap<(usize, u32), Rc<Vec<bool>>>>,
    callers: OnceCell<Callers>,
    writes: OnceCell<Writes>,
    depth: Cell<usize>,
}

fn constant(value: &Const) -> Expr {
    match value {
        Const::Int(number) => Expr::Int(i64::from(*number)),
        Const::Long(number) => Expr::Int(*number),
        Const::Text(text) => Expr::Text(text.clone()),
        Const::Class(name) => Expr::Class(name.clone()),
        _ => Expr::Unknown,
    }
}

impl<'a> Eval<'a> {
    pub fn new(program: &'a Program) -> Eval<'a> {
        Eval {
            program,
            exprs: Exprs::default(),
            flows: program
                .all()
                .iter()
                .filter(|flow| !callers::is_made_by_the_compiler(flow.def()))
                .cloned()
                .collect(),
            nodes: RefCell::default(),
            returned: RefCell::default(),
            given: RefCell::default(),
            callers: OnceCell::new(),
            writes: OnceCell::new(),
            depth: Cell::new(0),
        }
    }

    pub fn value(&self, flow: &Rc<MethodFlow>, sources: Sources<'_>) -> Id {
        self.exprs
            .any(sources.iter().map(|source| self.node(flow, *source as usize)))
    }

    pub fn operands(&self, flow: &Rc<MethodFlow>, index: usize) -> Vec<Id> {
        flow.operands(index)
            .iter()
            .map(|sources| self.value(flow, sources))
            .collect()
    }

    fn top(&self, flow: &Rc<MethodFlow>, index: usize) -> Id {
        flow.top(index).map_or(UNKNOWN, |sources| self.value(flow, sources))
    }

    pub fn node(&self, flow: &Rc<MethodFlow>, index: usize) -> Id {
        let key = (flow.id, index);
        if let Some(known) = self.nodes.borrow().get(&key) {
            return *known;
        }
        if self.depth.get() > DEEPEST {
            return UNKNOWN;
        }
        self.nodes.borrow_mut().insert(key, UNKNOWN);
        self.depth.set(self.depth.get() + 1);
        let made = self.made(flow, index);
        self.depth.set(self.depth.get() - 1);
        self.nodes.borrow_mut().insert(key, made);
        made
    }

    fn made(&self, flow: &Rc<MethodFlow>, index: usize) -> Id {
        let Some(insn) = flow.insn(index) else { return UNKNOWN };
        let call = |of: &[Id]| Expr::Call {
            place: Place { flow: flow.id, index },
            of: of.into(),
        };
        let expr = match &insn.operand {
            Operand::Var(slot) if is_load(flow, index) => return self.local(flow, index, u32::from(*slot)),
            Operand::Var(_) => return self.top(flow, index),
            Operand::Ldc(value) => constant(value),
            Operand::Int(number) if insn.opcode != NEWARRAY => Expr::Int(i64::from(*number)),
            Operand::Type(_) if insn.opcode == CHECKCAST => return self.top(flow, index),
            Operand::Type(class) if insn.opcode == NEW => return self.object(flow, index, class),
            Operand::Field(member) if insn.opcode == GETSTATIC => {
                Expr::Constant(Arc::from(format!("{}.{}", member.owner, member.name)))
            }
            Operand::Field(member) if insn.opcode == GETFIELD => {
                let class = self.declaring(&member.owner, &member.name);
                let field = Expr::Field {
                    of: self.top(flow, index),
                    class,
                    name: member.name.clone(),
                };
                return self.named(self.exprs.add(field), &member.name);
            }
            Operand::Method(_) if self.is_changed_later(flow, index) => call(&self.operands(flow, index)),
            Operand::Method(member) => return self.call(flow, index, member),
            Operand::Dynamic(_) => call(&self.operands(flow, index)),
            _ => match insn.opcode {
                ACONST_NULL => return NOTHING,
                ICONST_M1..=ICONST_5 => Expr::Int(i64::from(insn.opcode) - i64::from(ICONST_0)),
                LCONST_0 | LCONST_1 => Expr::Int(i64::from(insn.opcode - LCONST_0)),
                DUP | I2L | L2I => return self.top(flow, index),
                IADD..=DREM => call(&self.operands(flow, index)),
                _ => Expr::Unknown,
            },
        };
        self.exprs.add(expr)
    }

    fn named(&self, value: Id, name: &str) -> Id {
        if names::left_out(name) {
            self.exprs.add(Expr::LeftOut(value))
        } else {
            value
        }
    }

    fn local(&self, flow: &Rc<MethodFlow>, index: usize, slot: u32) -> Id {
        let Some(sources) = flow.local(index) else {
            return UNKNOWN;
        };
        let mut ways: Vec<Id> = sources.iter().map(|source| self.node(flow, *source as usize)).collect();
        if slot < flow.parameter_slot(usize::MAX) && self.is_given(flow, index, slot) {
            let changed = self.changes_parameter(flow, slot, 0);
            ways.push(if changed {
                UNKNOWN
            } else {
                self.exprs.add(Expr::Parameter(slot))
            });
        }
        let value = self.exprs.any(ways);
        flow.local_name(slot, index)
            .map_or(value, |name| self.named(value, name))
    }

    fn is_given(&self, flow: &MethodFlow, index: usize, slot: u32) -> bool {
        let known = self.given.borrow().get(&(flow.id, slot)).cloned();
        let reached = known.unwrap_or_else(|| {
            let found = Rc::new(reach::before_a_store(flow, slot));
            self.given.borrow_mut().insert((flow.id, slot), found.clone());
            found
        });
        reached.get(index).copied().unwrap_or(false)
    }

    fn returned(&self, flow: &Rc<MethodFlow>) -> Id {
        if let Some(known) = self.returned.borrow().get(&flow.id) {
            return *known;
        }
        self.returned.borrow_mut().insert(flow.id, UNKNOWN);
        let ends = (0..flow.len()).filter(|index| flow.reached(*index));
        let ends = ends.filter(|index| flow.is(*index, ARETURN) || flow.is(*index, LRETURN));
        let found = self.exprs.any(ends.map(|index| self.top(flow, index)));
        self.returned.borrow_mut().insert(flow.id, found);
        found
    }
}
