//! What is known about the values of a method at each of its nodes.
use super::super::constants;
use super::super::failures::exceptions::Exc;
use crate::java::bytecode::code::opcodes::{
    ACONST_NULL, ALOAD, ANEWARRAY, ASTORE, ATHROW, CHECKCAST, DUP, GETSTATIC, GOTO, IF_ICMPEQ, IF_ICMPLE, IFEQ, IFLE,
    IFNONNULL, IFNULL, ILOAD, INSTANCEOF, INVOKEDYNAMIC, IRETURN, ISTORE, MULTIANEWARRAY, NEW, NEWARRAY, RET, RETURN,
};
use crate::java::bytecode::code::{Operand, Switch};
use crate::java::bytecode::pool::Const;
use crate::java::effects::flow::fixed::int_constant;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Value {
    Unknown,
    Null,
    Int(i32),
    /// Some number above zero.
    Positive,
    /// `Optional.empty()`.
    Empty,
    /// Something other than `null`.
    Object,
    /// The exception a handler took.
    Caught,
}

/// The locals by slot.
pub type Locals = Vec<Value>;

/// The largest count that is kept exactly, so that the rounds of a loop come to an end.
const MOST: i32 = 4;
const BOXES: &[&str] = &["java/lang/Boolean", "java/lang/Integer"];

fn slots(flow: &MethodFlow) -> usize {
    let slot = |at: usize| match flow.insn(at).map(|insn| &insn.operand) {
        Some(Operand::Var(slot)) => usize::from(*slot) + 1,
        Some(Operand::Iinc { var, .. }) => usize::from(*var) + 1,
        _ => 0,
    };
    (0..flow.len()).map(slot).max().unwrap_or(0)
}

pub fn unknown(flow: &MethodFlow) -> Locals {
    vec![Value::Unknown; slots(flow)]
}

/// Reads the value a node put on the stack.
pub type Read<'r> = &'r dyn Fn(u32) -> Value;

fn joined(sources: &[u32], read: Read<'_>) -> Value {
    let mut found = sources.iter().map(|source| read(*source));
    let Some(first) = found.next() else {
        return Value::Caught;
    };
    if found.all(|other| other == first) {
        first
    } else {
        Value::Unknown
    }
}

fn operand(flow: &MethodFlow, at: usize, position: usize, read: Read<'_>) -> Value {
    flow.operands(at)
        .get(position)
        .map_or(Value::Unknown, |sources| joined(sources, read))
}

fn flag(value: bool) -> Value {
    Value::Int(i32::from(value))
}

fn called(flow: &MethodFlow, at: usize, read: Read<'_>) -> Value {
    let Some(call) = flow.call(at) else {
        return Value::Unknown;
    };
    let first = || operand(flow, at, 0, read);
    match (&*call.owner, &*call.name) {
        ("java/util/Optional", "empty") => Value::Empty,
        ("java/util/Optional", "of") => Value::Object,
        ("java/util/Optional", "ofNullable") => match first() {
            Value::Null => Value::Empty,
            Value::Object | Value::Caught => Value::Object,
            _ => Value::Unknown,
        },
        ("java/util/Optional", "isPresent") if first() == Value::Empty => flag(false),
        ("java/util/Optional", "isEmpty") if first() == Value::Empty => flag(true),
        ("java/util/Objects", "isNull" | "nonNull") => match first() {
            Value::Unknown => Value::Unknown,
            value => flag((value == Value::Null) == (&*call.name == "isNull")),
        },
        (owner, "valueOf" | "booleanValue" | "intValue") if BOXES.contains(&owner) => first(),
        _ if constants::asks_if_active(flow, at) => flag(true),
        _ => Value::Unknown,
    }
}

/// The value the node puts on the stack. `exc` is the exception a handler on the way took.
pub fn made(
    program: &Program,
    flow: &MethodFlow,
    at: usize,
    locals: &Locals,
    read: Read<'_>,
    exc: Option<&Exc>,
) -> Value {
    if let Some(number) = int_constant(flow, at) {
        return Value::Int(number);
    }
    let Some(insn) = flow.insn(at) else {
        return Value::Unknown;
    };
    match (insn.opcode, &insn.operand) {
        (ACONST_NULL, _) => Value::Null,
        (ILOAD..=ALOAD, Operand::Var(slot)) => locals.get(usize::from(*slot)).copied().unwrap_or(Value::Unknown),
        (DUP | CHECKCAST, _) => flow.top(at).map_or(Value::Unknown, |sources| joined(sources, read)),
        (NEW | NEWARRAY | ANEWARRAY | MULTIANEWARRAY | INVOKEDYNAMIC, _) => Value::Object,
        (_, Operand::Ldc(Const::Text(_) | Const::Class(_))) => Value::Object,
        (GETSTATIC, Operand::Field(field)) if &*field.owner == "java/lang/Boolean" => match &*field.name {
            "TRUE" => flag(true),
            "FALSE" => flag(false),
            _ => Value::Unknown,
        },
        (INSTANCEOF, Operand::Type(kind)) => match (operand(flow, at, 0, read), exc) {
            (Value::Null, _) => flag(false),
            (Value::Caught, Some(exc)) if program.index.is_subtype(&exc.kind, kind) => flag(true),
            (Value::Caught, Some(exc)) if !exc.open() => flag(false),
            _ => Value::Unknown,
        },
        (_, Operand::Method(_)) => called(flow, at, read),
        _ => Value::Unknown,
    }
}

/// What the node leaves in the locals.
pub fn stored(flow: &MethodFlow, at: usize, locals: &mut Locals, read: Read<'_>) {
    let Some(insn) = flow.insn(at) else { return };
    match &insn.operand {
        Operand::Var(slot) if (ISTORE..=ASTORE).contains(&insn.opcode) => {
            locals[usize::from(*slot)] = operand(flow, at, 0, read);
        }
        Operand::Iinc { var, .. } => {
            let step = step(flow, at);
            let slot = &mut locals[usize::from(*var)];
            *slot = match *slot {
                Value::Int(number) if (-1..=MOST).contains(&number.saturating_add(step)) => Value::Int(number + step),
                Value::Int(number) if number >= 0 && step > 0 => Value::Positive,
                Value::Positive if step > 0 => Value::Positive,
                _ => Value::Unknown,
            };
        }
        _ => {}
    }
}

fn step(flow: &MethodFlow, at: usize) -> i32 {
    match flow.insn(at).map(|insn| &insn.operand) {
        Some(Operand::Iinc { by, .. }) => i32::from(*by),
        _ => 0,
    }
}

/// Whether the conditional jump at the node is taken; `None` when the values do not say.
pub fn jumps(flow: &MethodFlow, at: usize, read: Read<'_>) -> Option<bool> {
    use Value::{Int, Null, Positive, Unknown};
    let opcode = flow.insn(at)?.opcode;
    let left = operand(flow, at, 0, read);
    match opcode {
        IFNULL | IFNONNULL => match left {
            Unknown => None,
            value => Some((value == Null) == (opcode == IFNULL)),
        },
        IFEQ..=IFLE => {
            let number = match left {
                Int(number) => number,
                Positive => 1,
                _ => return None,
            };
            compared(opcode - IFEQ, number, 0)
        }
        IF_ICMPEQ..=IF_ICMPLE => match (left, operand(flow, at, 1, read)) {
            (Int(left), Int(right)) => compared(opcode - IF_ICMPEQ, left, right),
            _ => None,
        },
        _ => None,
    }
}

/// The comparisons in the order of their opcodes.
fn compared(which: u8, left: i32, right: i32) -> Option<bool> {
    Some(match which {
        0 => left == right,
        1 => left != right,
        2 => left < right,
        3 => left >= right,
        4 => left > right,
        _ => left <= right,
    })
}

/// The case a `switch` on a known number takes.
pub fn chosen(flow: &MethodFlow, at: usize, switch: &Switch, read: Read<'_>) -> Option<usize> {
    let Value::Int(number) = operand(flow, at, 0, read) else {
        return None;
    };
    let position = if switch.keys.is_empty() {
        usize::try_from(i64::from(number) - i64::from(switch.min))
            .ok()
            .filter(|_| number <= switch.max)
    } else {
        switch.keys.iter().position(|key| *key == number)
    };
    Some(
        position
            .and_then(|position| switch.targets.get(position))
            .map_or(switch.default, |target| *target) as usize,
    )
}

/// The nodes that can run right after one, handlers left out; empty when the method ends there.
pub fn onward(flow: &MethodFlow, at: usize) -> Vec<usize> {
    let Some(insn) = flow.insn(at) else { return vec![at + 1] };
    match &insn.operand {
        Operand::Jump(target) if insn.opcode == GOTO => vec![*target as usize],
        Operand::Jump(target) => vec![*target as usize, at + 1],
        Operand::Switch(switch) => std::iter::once(&switch.default)
            .chain(&switch.targets)
            .map(|target| *target as usize)
            .collect(),
        _ if (IRETURN..=RETURN).contains(&insn.opcode) || insn.opcode == ATHROW || insn.opcode == RET => Vec::new(),
        _ => vec![at + 1],
    }
}

/// The locals before each node, whatever way led there; `None` for a node nothing leads to.
pub fn before(program: &Program, flow: &MethodFlow) -> Vec<Option<Locals>> {
    let blocks = flow.def().code.as_ref().map_or(&[][..], |code| &code.try_catch[..]);
    let mut found: Vec<Option<Locals>> = vec![None; flow.len()];
    let mut queue = VecDeque::from([0]);
    found[0] = Some(unknown(flow));
    while let Some(at) = queue.pop_front() {
        let Some(mut locals) = found[at].clone() else { continue };
        let entry = locals.clone();
        stored(flow, at, &mut locals, &|source| {
            at_node(program, flow, source, &found, 0)
        });
        let covers = blocks
            .iter()
            .filter(|block| (block.start..block.end).contains(&(at as u32)));
        let handlers = covers.map(|block| (block.handler as usize, &entry));
        for (next, values) in onward(flow, at).into_iter().map(|next| (next, &locals)).chain(handlers) {
            let Some(place) = found.get_mut(next) else { continue };
            let changed = match place {
                None => {
                    *place = Some(values.clone());
                    true
                }
                Some(known) => {
                    let mut changed = false;
                    for (old, _) in known.iter_mut().zip(values).filter(|(old, new)| old != new) {
                        changed |= *old != Value::Unknown;
                        *old = Value::Unknown;
                    }
                    changed
                }
            };
            if changed {
                queue.push_back(next);
            }
        }
    }
    found
}

/// The value a node made, from the locals before it.
fn at_node(program: &Program, flow: &MethodFlow, at: u32, all: &[Option<Locals>], depth: usize) -> Value {
    let Some(Some(locals)) = all.get(at as usize).filter(|_| depth < 8) else {
        return Value::Unknown;
    };
    made(
        program,
        flow,
        at as usize,
        locals,
        &|source| at_node(program, flow, source, all, depth + 1),
        None,
    )
}
