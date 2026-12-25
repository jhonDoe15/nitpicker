//! The code of a class file's methods as ASM's `ClassReader` visits it (ArchUnit reads classes through ASM with no
//! parsing options), from the shared class reader (`java::bytecode`): the exception table first, then the method's
//! nodes in ASM's order, a label with the line numbers ASM visits there, and the instructions. A label is named by
//! its node index.
pub mod tries;

use crate::java::bytecode::class::{ClassFile, Options};
use crate::java::bytecode::code::{Code, Node, Operand};
use crate::java::bytecode::pool::Const;

pub struct Method {
    pub access: u16,
    pub name: String,
    pub descriptor: String,
    pub events: Vec<Event>,
}

pub enum Event {
    TryCatch {
        start: usize,
        end: usize,
        handler: usize,
        caught: Option<String>,
    },
    Label(usize),
    Line(usize, usize),
    Invoke {
        opcode: u8,
        owner: String,
        name: String,
        descriptor: String,
    },
    /// An `invokedynamic`: its bootstrap method's class and the second bootstrap argument when it is a method handle.
    Dynamic {
        bootstrap: String,
        handle: Option<(String, String, String)>,
    },
    InstanceOf(String),
    Op(u8),
}

const INSTANCEOF: u8 = 0xc1;

fn dotted(name: &str) -> String {
    name.replace('/', ".")
}

/// The class file's binary name with dots and its methods, in class-file order; `None` when ASM cannot read it.
pub fn read(data: &[u8]) -> Option<(String, Vec<Method>)> {
    let class = ClassFile::read(data, Options::default()).ok()?;
    let methods = class
        .methods
        .iter()
        .map(|method| Method {
            access: (method.access & 0xffff) as u16,
            name: method.name.to_string(),
            descriptor: method.desc.to_string(),
            events: method.code.as_ref().map(events).unwrap_or_default(),
        })
        .collect();
    Some((dotted(&class.name), methods))
}

fn events(code: &Code) -> Vec<Event> {
    let mut events: Vec<Event> = code
        .try_catch
        .iter()
        .map(|block| Event::TryCatch {
            start: block.start as usize,
            end: block.end as usize,
            handler: block.handler as usize,
            caught: block.kind.as_deref().map(dotted),
        })
        .collect();
    for (index, node) in code.nodes.iter().enumerate() {
        match node {
            Node::Label => events.push(Event::Label(index)),
            Node::Line { line, start } => events.push(Event::Line(*start as usize, usize::from(*line))),
            Node::Frame { .. } => {}
            Node::Insn(insn) => events.push(match &insn.operand {
                Operand::Method(member) => Event::Invoke {
                    opcode: insn.opcode,
                    owner: dotted(&member.owner),
                    name: member.name.to_string(),
                    descriptor: member.desc.to_string(),
                },
                Operand::Dynamic(call) => {
                    let target = match call.arguments.get(1) {
                        Some(Const::Handle(handle)) if handle.member.desc.starts_with('(') => {
                            let member = &handle.member;
                            Some((dotted(&member.owner), member.name.to_string(), member.desc.to_string()))
                        }
                        _ => None,
                    };
                    Event::Dynamic {
                        bootstrap: dotted(&call.bootstrap.member.owner),
                        handle: target,
                    }
                }
                Operand::Type(kind) if insn.opcode == INSTANCEOF => Event::InstanceOf(dotted(kind)),
                _ => Event::Op(insn.opcode),
            }),
        }
    }
    events
}
