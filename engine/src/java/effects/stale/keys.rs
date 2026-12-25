//! What an identifier is, so that two calls can be seen to name the same row: the parameter, the instruction or the
//! getter chain a value comes from.
use crate::java::bytecode::code::opcodes::{ALOAD, GETFIELD, INVOKESTATIC, IRETURN, RETURN};
use crate::java::bytecode::code::{Node, Operand};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;

const BOXES: &[&str] = &[
    "java/lang/Long",
    "java/lang/Integer",
    "java/lang/Short",
    "java/lang/Number",
];
const UNWRAPS: &[&str] = &["get", "orElseThrow", "orElse", "orElseGet"];
const DEPTH: usize = 8;

#[derive(Debug, Clone, PartialEq)]
pub enum Key {
    /// The parameter in this slot, never assigned again.
    Parameter(u32),
    /// The value an instruction makes.
    Made(usize),
    Getter(Box<Key>, String),
    Constant(String),
}

impl Key {
    /// The instructions that must not run again between two uses of the key for it to be the same value.
    pub fn made(&self) -> Option<usize> {
        match self {
            Key::Made(index) => Some(*index),
            Key::Getter(inner, _) => inner.made(),
            _ => None,
        }
    }

    /// The key in the caller of the method, given what the caller passes for each parameter slot.
    pub fn lifted(&self, passed: &dyn Fn(u32) -> Option<Key>) -> Option<Key> {
        match self {
            Key::Parameter(slot) => passed(*slot),
            Key::Getter(inner, name) => Some(Key::Getter(Box::new(inner.lifted(passed)?), name.clone())),
            Key::Constant(text) => Some(Key::Constant(text.clone())),
            Key::Made(_) => None,
        }
    }
}

/// Whether the call takes a value out of an `Optional`, or hands it on.
pub fn unwraps(flow: &MethodFlow, index: usize) -> bool {
    flow.call(index)
        .is_some_and(|call| &*call.owner == "java/util/Optional" && UNWRAPS.contains(&&*call.name))
}

fn getter(name: &str) -> bool {
    let rest = name.strip_prefix("get").or_else(|| name.strip_prefix("is"));
    name != "getClass" && rest.is_some_and(|rest| rest.starts_with(|first: char| first.is_uppercase()))
}

/// What the value is, or `None` when more than one can reach the place.
pub fn of(program: &Program, flow: &MethodFlow, value: Option<Sources<'_>>) -> Option<Key> {
    within(program, flow, value, 0)
}

fn within(program: &Program, flow: &MethodFlow, value: Option<Sources<'_>>, depth: usize) -> Option<Key> {
    let found = Origins::new(flow).identity(value);
    let index = match (found.terminals.items(), found.parameters.items()) {
        ([], [slot]) => return Some(Key::Parameter(*slot)),
        ([index], []) if depth < DEPTH => *index as usize,
        _ => return None,
    };
    let insn = flow.insn(index)?;
    if let Operand::Ldc(constant) = &insn.operand {
        return Some(Key::Constant(format!("{constant:?}")));
    }
    let Some(call) = flow.call(index) else {
        return Some(Key::Made(index));
    };
    let takes = descriptor::argument_count(&call.desc);
    if BOXES.contains(&&*call.owner) && (&*call.name == "valueOf" || call.name.ends_with("Value")) {
        let first = flow.operands(index).first().copied();
        return within(program, flow, first, depth + 1);
    }
    if unwraps(flow, index) {
        return within(program, flow, flow.receiver(index), depth + 1);
    }
    if takes == 0
        && !flow.is(index, INVOKESTATIC)
        && accessor(program, call)
        && let Some(inner) = within(program, flow, flow.receiver(index), depth + 1)
    {
        return Some(Key::Getter(Box::new(inner), call.name.to_string()));
    }
    Some(Key::Made(index))
}

/// Whether the call only reads a field of its receiver: the body says so for a project class, the name for a library
/// one.
pub fn accessor(program: &Program, call: &Member) -> bool {
    match program.declaration(&call.owner, &call.name, &call.desc) {
        Some((owner, method)) => {
            let code = owner.method(method).code.as_ref();
            let insns: Vec<_> = code
                .map_or(&[][..], |code| &code.nodes)
                .iter()
                .filter_map(Node::insn)
                .collect();
            matches!(&insns[..], [load, field, end]
                if load.opcode == ALOAD && field.opcode == GETFIELD && (IRETURN..=RETURN).contains(&end.opcode))
        }
        None => getter(&call.name) && !program.index.is_project(&call.owner),
    }
}
