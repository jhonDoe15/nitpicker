//! What the code of a class names, for the questions a view asks of every class it holds.
use crate::java::bytecode::class::ClassFile;
use crate::java::bytecode::code::opcodes::NEW;
use crate::java::bytecode::code::{Node, Operand};
use crate::java::bytecode::pool::{Const, Handle};
use rustc_hash::FxHashSet;
use std::sync::Arc;

#[derive(Default)]
pub struct Named {
    /// The classes the code makes with `new` or a reference to their constructor, or names as a class literal.
    pub made: FxHashSet<Arc<str>>,
    /// The names of the methods the code calls.
    called: FxHashSet<Arc<str>>,
}

impl Named {
    pub fn of(class: &ClassFile) -> Named {
        let mut named = Named::default();
        let code = class.methods.iter().filter_map(|method| method.code.as_ref());
        for insn in code.flat_map(|code| code.nodes.iter().filter_map(Node::insn)) {
            match &insn.operand {
                Operand::Method(call) => named.call(&call.name),
                Operand::Type(name) if insn.opcode == NEW => named.make(name),
                Operand::Ldc(Const::Class(name)) => named.make(name),
                Operand::Dynamic(call) => call.arguments.iter().for_each(|argument| match argument {
                    Const::Handle(Handle { member, .. }) if &*member.name == "<init>" => named.make(&member.owner),
                    _ => {}
                }),
                _ => {}
            }
        }
        named
    }

    fn make(&mut self, name: &Arc<str>) {
        if !self.made.contains(name) {
            self.made.insert(name.clone());
        }
    }

    fn call(&mut self, name: &Arc<str>) {
        if !self.called.contains(name) {
            self.called.insert(name.clone());
        }
    }

    /// Whether the code calls a method of one of the names.
    pub fn calls_any(&self, names: &[&str]) -> bool {
        names.iter().any(|name| self.called.contains(*name))
    }
}
