use super::super::eval::Eval;
use super::super::exprs::{Expr, Id};
use super::refused::{Outside, Test};
use crate::java::bytecode::code::opcodes::{
    IF_ICMPEQ, IF_ICMPGE, IF_ICMPGT, IF_ICMPLE, IF_ICMPLT, IF_ICMPNE, IFEQ, IFGE, IFGT, IFLE, IFLT, IFNE, LCMP,
};
use crate::java::effects::flow::method::MethodFlow;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Value {
    Day(i64),
    Number(i64),
}

#[derive(Debug, Clone, Copy)]
struct Measured {
    value: Value,
    of_start: bool,
    of_end: bool,
}

impl Measured {
    fn number(value: i64) -> Measured {
        Measured {
            value: Value::Number(value),
            of_start: false,
            of_end: false,
        }
    }

    fn with(self, other: Measured, value: Value) -> Measured {
        let (of_start, of_end) = (self.of_start || other.of_start, self.of_end || other.of_end);
        Measured {
            value,
            of_start,
            of_end,
        }
    }
}

pub struct SameDay<'a> {
    pub eval: &'a Eval<'a>,
    pub days: (&'a [Id], &'a [Id]),
    pub outside: Outside<'a>,
}

impl SameDay<'_> {
    pub fn tests(&self, flow: &Rc<MethodFlow>) -> Vec<Test> {
        (0..flow.len()).filter_map(|jump| self.test(flow, jump)).collect()
    }

    fn test(&self, flow: &Rc<MethodFlow>, jump: usize) -> Option<Test> {
        let (target, opcode) = (flow.jump(jump)?, flow.insn(jump)?.opcode);
        let of = flow.operands(jump);
        let compared = match of[..] {
            [[only]] if flow.is(*only as usize, LCMP) => self.eval.operands(flow, *only as usize),
            _ => self.eval.operands(flow, jump),
        };
        let measured: Option<Vec<Measured>> = compared.iter().map(|id| self.measure((self.outside)(*id), 0)).collect();
        let (left, right) = match measured?[..] {
            [left] => (left, Measured::number(0)),
            [left, right] => (left, right),
            _ => return None,
        };
        let (Value::Number(one), Value::Number(other)) = (left.value, right.value) else {
            return None;
        };
        let both = left.with(right, left.value);
        if !both.of_start || !both.of_end {
            return None;
        }
        let jumps = match opcode {
            IFEQ | IF_ICMPEQ => one == other,
            IFNE | IF_ICMPNE => one != other,
            IFLT | IF_ICMPLT => one < other,
            IFGE | IF_ICMPGE => one >= other,
            IFGT | IF_ICMPGT => one > other,
            IFLE | IF_ICMPLE => one <= other,
            _ => return None,
        };
        let (equal, otherwise) = if jumps { (target, jump + 1) } else { (jump + 1, target) };
        Some(Test { equal, otherwise })
    }

    fn measure(&self, id: Id, depth: usize) -> Option<Measured> {
        let exprs = &self.eval.exprs;
        let ways = exprs.ways(id);
        let one_of = |days: &[Id]| ways.iter().any(|way| days.contains(way));
        let (of_start, of_end) = (one_of(self.days.0), one_of(self.days.1));
        if of_start || of_end {
            return Some(Measured {
                value: Value::Day(0),
                of_start,
                of_end,
            });
        }
        match exprs.get(id) {
            Expr::Int(number) => Some(Measured::number(number)),
            Expr::Step { name, of } if depth < 6 => self.step(&name, &of, depth + 1),
            _ => None,
        }
    }

    fn step(&self, name: &str, of: &[Id], depth: usize) -> Option<Measured> {
        let of = match (name, of) {
            ("between", [_, start, end]) => vec![*start, *end],
            ("until", [start, end, _]) => vec![*start, *end],
            _ => of.to_vec(),
        };
        let of: Option<Vec<Measured>> = of.iter().map(|id| self.measure(*id, depth)).collect();
        match of?[..] {
            [one] => one_of_a_period(name, one),
            [one, other] => {
                let (Value::Day(first), second) = (one.value, other.value) else {
                    return None;
                };
                let value = match (name, second) {
                    ("plusDays", Value::Number(days)) => Value::Day(first + days),
                    ("minusDays", Value::Number(days)) => Value::Day(first - days),
                    ("isAfter", Value::Day(second)) => Value::Number(i64::from(first > second)),
                    ("isBefore", Value::Day(second)) => Value::Number(i64::from(first < second)),
                    ("between" | "until", Value::Day(second)) => Value::Number(second - first),
                    _ => return None,
                };
                Some(one.with(other, value))
            }
            _ => None,
        }
    }
}

fn one_of_a_period(name: &str, one: Measured) -> Option<Measured> {
    let Value::Number(days) = one.value else { return None };
    let number = match name {
        "getDays" => days,
        "isZero" => i64::from(days == 0),
        "isNegative" => i64::from(days < 0),
        _ => return None,
    };
    Some(Measured {
        value: Value::Number(number),
        ..one
    })
}
