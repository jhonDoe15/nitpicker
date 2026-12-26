use super::super::eval::Eval;
use super::super::eval::calls::slots;
use super::super::exprs::Id;
use super::super::exprs::rewrite::Rewrite;
use super::super::queries::compared::{next, only, ways};
use super::measured::SameDay;
use crate::java::bytecode::code::opcodes::{IFEQ, IFGE, IFGT, IFLE, IFLT, IFNE, IRETURN, RETURN};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::reach;
use rustc_hash::FxHashMap;
use std::rc::Rc;

const COMPARISONS: &[&str] = &["isBefore", "isAfter", "isEqual", "equals", "compareTo"];

pub type Outside<'a> = &'a dyn Fn(Id) -> Id;

pub struct Test {
    pub equal: usize,
    pub otherwise: usize,
}

fn when_equal(flow: &MethodFlow, index: usize) -> Option<Test> {
    let name = &*flow.call(index)?.name;
    if name != "compareTo" {
        let (when, otherwise) = ways(flow, index)?;
        let same = name.starts_with("isE") || name == "equals";
        return Some(if same {
            Test { equal: when, otherwise }
        } else {
            Test {
                equal: otherwise,
                otherwise: when,
            }
        });
    }
    let jump = next(flow, index)?;
    let (target, on) = (flow.jump(jump)?, jump + 1);
    match flow.insn(jump)?.opcode {
        IFEQ | IFLE | IFGE => Some(Test {
            equal: target,
            otherwise: on,
        }),
        IFNE | IFLT | IFGT => Some(Test {
            equal: on,
            otherwise: target,
        }),
        _ => None,
    }
}

pub struct Refusals<'a> {
    pub eval: &'a Eval<'a>,
}

impl Refusals<'_> {
    fn tests(&self, flow: &Rc<MethodFlow>, given: Option<&FxHashMap<u32, Id>>, days: (&[Id], &[Id])) -> Vec<Test> {
        let comparisons = (0..flow.len()).filter(|index| flow.calls_one_of(*index, COMPARISONS));
        let outside = |id: Id| given.map_or(id, |slots| self.eval.exprs.rewrite(id, &Rewrite { slots, call: None }));
        let both = |index: &usize| {
            let of: Vec<Id> = self.eval.operands(flow, *index).into_iter().map(outside).collect();
            let [left, right] = of[..] else { return false };
            let one = |id: Id, days: &[Id]| self.eval.exprs.ways(id).iter().any(|way| days.contains(way));
            one(left, days.0) && one(right, days.1) || one(left, days.1) && one(right, days.0)
        };
        let named = comparisons.filter(both).filter_map(|index| when_equal(flow, index));
        let counted = SameDay {
            eval: self.eval,
            days,
            outside: &outside,
        }
        .tests(flow);
        named.chain(counted).collect()
    }

    pub fn one_day(&self, flow: &Rc<MethodFlow>, at: usize, starts: &[Id], ends: &[Id]) -> bool {
        let handled = |test: &Test| {
            only(flow, test.equal, test.otherwise)
                .into_iter()
                .any(|index| flow.calls_one_of(index, &["atStartOfDay", "atTime", "plusDays"]))
        };
        let refused =
            |test: Test| !reach::from(flow, test.equal)[at] && reach::from(flow, test.otherwise)[at] && !handled(&test);
        self.tests(flow, None, (starts, ends)).into_iter().any(refused) || self.by_a_check(flow, starts, ends)
    }

    fn by_a_check(&self, flow: &Rc<MethodFlow>, starts: &[Id], ends: &[Id]) -> bool {
        if starts.is_empty() || ends.is_empty() {
            return false;
        }
        (0..flow.len()).any(|index| {
            let Some(member) = flow.call(index) else { return false };
            let Some(body) = self.eval.body(flow, index, member) else {
                return false;
            };
            let given = slots(&body, &self.eval.operands(flow, index));
            let throws = |test: Test| {
                let after = reach::from(&body, test.equal);
                !(0..body.len()).any(|at| {
                    after[at]
                        && body
                            .insn(at)
                            .is_some_and(|insn| (IRETURN..=RETURN).contains(&insn.opcode))
                })
            };
            self.tests(&body, Some(&given), (starts, ends)).into_iter().any(throws)
        })
    }
}
