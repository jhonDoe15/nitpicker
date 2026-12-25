use super::super::exprs::rewrite::Rewrite;
use super::super::exprs::{Expr, Id, Place};
use super::Eval;
use crate::java::bytecode::code::opcodes::{INVOKESPECIAL, INVOKESTATIC};
use crate::java::bytecode::descriptor::{object_name, returns};
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::stale::value::{slot, target};
use rustc_hash::FxHashMap;
use std::rc::Rc;

const STRUCTURAL: &[&str] = &["jakarta/persistence/criteria/", "javax/persistence/criteria/"];

impl Eval<'_> {
    pub(super) fn call(&self, flow: &Rc<MethodFlow>, index: usize, member: &Member) -> Id {
        let of = self.operands(flow, index);
        let place = Place { flow: flow.id, index };
        if let Some(value) = self.time_call(member, &of, place) {
            return value;
        }
        if STRUCTURAL.iter().any(|package| member.owner.starts_with(package)) {
            return self.exprs.step(&member.name, &of);
        }
        let gives = returns(&member.desc);
        let body = self
            .body(flow, index, member)
            .filter(|_| object_name(gives).is_some() || gives == "J");
        let Some(body) = body else {
            return self.exprs.add(Expr::Call { place, of: of.into() });
        };
        let slots = slots(&body, &of);
        self.exprs.rewrite(
            self.returned(&body),
            &Rewrite {
                slots: &slots,
                call: Some(place),
            },
        )
    }

    pub fn body(&self, flow: &MethodFlow, index: usize, member: &Member) -> Option<Rc<MethodFlow>> {
        let program = self.program;
        program.index.node(&member.owner)?;
        if flow.is(index, INVOKESTATIC) || flow.is(index, INVOKESPECIAL) {
            let (owner, method) = program.declaration(&member.owner, &member.name, &member.desc)?;
            return program.body(&owner, method).filter(|flow| flow.analyzed());
        }
        target(program, member)
    }
}

pub fn slots(body: &MethodFlow, of: &[Id]) -> FxHashMap<u32, Id> {
    of.iter()
        .enumerate()
        .map(|(position, value)| (slot(body, position), *value))
        .collect()
}
