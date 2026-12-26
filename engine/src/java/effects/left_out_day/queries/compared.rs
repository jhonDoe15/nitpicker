use super::super::columns::Column;
use super::super::exprs::{Expr, Id};
use super::{Bound, Limit, Queries};
use crate::java::bytecode::code::opcodes::{
    ASTORE, ATHROW, GOTO, ICONST_0, ICONST_1, IFEQ, IFNE, IINC, IRETURN, ISTORE, POP, POP2, PUTFIELD, PUTSTATIC,
};
use crate::java::bytecode::descriptor::returns;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::reach;
use std::rc::Rc;

const COMPARISONS: &[&str] = &["isAfter", "isBefore", "after", "before"];
const TIMES: &[&str] = &["java/time/", "java/util/Date", "java/sql/Timestamp"];
const LONGEST_WAY: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    Kept,
    Dropped,
    Unclear,
}

pub fn next(flow: &MethodFlow, index: usize) -> Option<usize> {
    (index + 1..flow.len()).find(|at| flow.insn(*at).is_some())
}

pub fn ways(flow: &MethodFlow, call: usize) -> Option<(usize, usize)> {
    let jump = next(flow, call)?;
    let (target, on) = (flow.jump(jump)?, jump + 1);
    match flow.insn(jump)?.opcode {
        IFEQ => Some((on, target)),
        IFNE => Some((target, on)),
        _ => None,
    }
}

fn answer(flow: &MethodFlow, start: usize) -> Option<bool> {
    let (mut at, mut value) = (start, None);
    for _ in 0..LONGEST_WAY {
        let Some(insn) = flow.insn(at) else {
            at += 1;
            continue;
        };
        match insn.opcode {
            GOTO => at = flow.jump(at)?,
            ICONST_0 | ICONST_1 => (value, at) = (Some(insn.opcode == ICONST_1), at + 1),
            IRETURN => return value,
            _ => return None,
        }
    }
    None
}

pub fn only(flow: &MethodFlow, start: usize, other: usize) -> Vec<usize> {
    let (own, others) = (reach::from(flow, start), reach::from(flow, other));
    (0..flow.len()).filter(|at| own[*at] && !others[*at]).collect()
}

fn works(flow: &MethodFlow, at: usize) -> bool {
    let Some(insn) = flow.insn(at) else { return false };
    let leaves = |index: usize| flow.insn(index).is_some_and(|after| matches!(after.opcode, POP | POP2));
    match insn.opcode {
        ISTORE..=ASTORE | IINC | PUTFIELD | PUTSTATIC | ATHROW => true,
        _ => flow
            .call(at)
            .is_some_and(|call| returns(&call.desc) == "V" || next(flow, at).is_some_and(leaves)),
    }
}

fn way(flow: &MethodFlow, start: usize, other: usize, head: Option<usize>) -> Way {
    if returns(&flow.def().desc) == "Z" {
        return match answer(flow, start) {
            Some(true) => Way::Kept,
            Some(false) => Way::Dropped,
            None => Way::Unclear,
        };
    }
    let Some(head) = head else { return Way::Unclear };
    let within = |start: usize| {
        if start == head {
            vec![false; flow.len()]
        } else {
            reach::until(flow, start, head)
        }
    };
    let (own, others) = (within(start), within(other));
    let does = |mine: &[bool], other: &[bool]| (0..flow.len()).any(|at| mine[at] && !other[at] && works(flow, at));
    match (does(&own, &others), does(&others, &own)) {
        (false, true) => Way::Dropped,
        (true, _) => Way::Kept,
        _ => Way::Unclear,
    }
}

pub fn loop_around(flow: &MethodFlow, index: usize) -> Option<usize> {
    let back = (index..flow.len()).filter_map(|at| flow.jump(at));
    back.filter(|target| *target <= index).max()
}

impl Queries<'_> {
    pub fn compared(&self, flow: &Rc<MethodFlow>) -> Vec<Limit> {
        let mut found = Vec::new();
        for index in 0..flow.len() {
            let Some(call) = flow.call(index).filter(|call| COMPARISONS.contains(&&*call.name)) else {
                continue;
            };
            if !TIMES.iter().any(|start| call.owner.starts_with(start)) {
                continue;
            }
            let of = self.eval.operands(flow, index);
            let after = call.name.eq_ignore_ascii_case("isAfter") || &*call.name == "after";
            let [left, right] = of[..] else { continue };
            let (column, value, after, group) = match (self.row_column(left), self.row_column(right)) {
                (Some((column, row)), None) => (column, right, after, row.0 as usize),
                (None, Some((column, row))) => (column, left, !after, row.0 as usize),
                _ => continue,
            };
            let Some((when, otherwise)) = ways(flow, index) else {
                continue;
            };
            let head = loop_around(flow, index);
            let outcome = (way(flow, when, otherwise, head), way(flow, otherwise, when, head));
            let bound = match (after, outcome) {
                (true, (Way::Dropped, Way::Kept | Way::Unclear)) => Bound::Last { included: true },
                (false, (Way::Kept | Way::Unclear, Way::Dropped)) => Bound::Last { included: false },
                (false, (Way::Dropped, _)) | (true, (_, Way::Dropped)) => Bound::First,
                _ => continue,
            };
            found.push(Limit {
                column,
                bound,
                value,
                index,
                group,
            });
        }
        found
    }

    fn row_column(&self, value: Id) -> Option<(Column, Id)> {
        let Expr::Field { of, class, name } = self.eval.exprs.get(value) else {
            return None;
        };
        let field = self.eval.ask_field(&class, &name, |_, field| {
            super::super::columns::types::holds_moments(&field.desc)
        });
        field.filter(|holds| *holds).map(|_| (Column::of(&class, &name), of))
    }
}
