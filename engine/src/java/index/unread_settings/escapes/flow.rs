use super::super::shapes::Shapes;
use super::super::shapes::binding::checks_null;
use crate::java::bytecode::class::{ACC_STATIC, ClassFile, Method};
use crate::java::bytecode::code::{Insn, InvokeDynamic, Node, Operand, opcodes};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::frames::{Analysis, Frames, analyze};
use crate::java::index::query::View;
use crate::java::index::summary::Symbol;
use std::collections::HashSet;

const LAMBDA_FACTORY: &str = "java/lang/invoke/LambdaMetafactory";
const RECORD_METHODS: &str = "java/lang/runtime/ObjectMethods";
const ANYTHING: [&str; 3] = ["java/lang/Object", "java/io/Serializable", "java/lang/Comparable"];
const HANDS_OUT_THE_OBJECT: [&str; 2] = ["toString", "getClass"];

pub struct Flow<'a> {
    pub view: &'a View<'a>,
    pub tracked: &'a HashSet<Symbol>,
    pub shapes: &'a Shapes,
}

struct Held {
    desc: String,
    types: Vec<Symbol>,
}

struct Body<'a> {
    flow: &'a Flow<'a>,
    nodes: &'a [Node],
    frames: Frames,
    slots: Vec<(usize, String)>,
}

impl Flow<'_> {
    pub fn method(&self, class: &ClassFile, method: &Method, escaped: &mut HashSet<Symbol>) {
        let Some(code) = &method.code else { return };
        let frames = match analyze(&class.name, method) {
            Analysis::Empty => return,
            Analysis::Ready(frames) => frames,
            Analysis::Oversized | Analysis::Failed => {
                escaped.extend(self.tracked);
                return;
            }
        };
        let body = Body { flow: self, nodes: &code.nodes, frames, slots: parameter_slots(&class.name, method) };
        for (at, insn) in code.nodes.iter().enumerate().filter_map(|(at, node)| Some((at, node.insn()?))) {
            if body.frames.reached(at) {
                body.instruction(at, insn, descriptor::returns(&method.desc), escaped);
            }
        }
    }

    fn held(&self, desc: &str) -> Option<Held> {
        let name = self.view.index.names.find(descriptor::object_name(desc)?)?;
        self.tracked.contains(&name).then(|| Held { desc: desc.to_string(), types: vec![name] })
    }

    fn member(&self, member: &Member, separator: &str, desc: &str) -> Option<Held> {
        self.held(desc).or_else(|| {
            let types = self.shapes.containers.get(&format!("{}#{}{separator}{}", member.owner, member.name, member.desc))?;
            Some(Held { desc: desc.to_string(), types: types.iter().copied().collect() })
        })
    }

    fn keeps_type(&self, held: &Held, desc: &str) -> bool {
        if held.desc == desc {
            return true;
        }
        let Some(wanted) = descriptor::object_name(desc) else { return false };
        if self.held(&held.desc).is_none() {
            return wanted.starts_with("java/util/") || wanted == "java/lang/Iterable";
        }
        let Some(symbol) = self.view.index.names.find(wanted).filter(|_| !ANYTHING.contains(&wanted)) else { return false };
        let carried = held.types.iter().all(|name| !self.shapes.types.contains_key(name));
        (carried || self.tracked.contains(&symbol))
            && held.types.iter().all(|name| self.view.ancestors(*name).contains(&symbol))
    }
}

fn parameter_slots(owner: &str, method: &Method) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut slot = 0;
    if method.access & ACC_STATIC == 0 {
        found.push((0, format!("L{owner};")));
        slot = 1;
    }
    for argument in descriptor::arguments(&method.desc) {
        found.push((slot, argument.to_string()));
        slot += usize::from(descriptor::size(argument));
    }
    found
}

impl Body<'_> {
    fn stack(&self, at: usize, below_top: usize) -> Vec<Held> {
        let size = self.frames.stack_size(at);
        let mut found = Vec::new();
        if let Some(position) = size.checked_sub(below_top + 1) {
            self.values(self.frames.stack(at, position), &mut HashSet::new(), &mut found);
        }
        found
    }

    fn values(&self, producers: &[u32], seen: &mut HashSet<u32>, found: &mut Vec<Held>) {
        for producer in producers {
            if seen.insert(*producer) {
                self.value(*producer as usize, seen, found);
            }
        }
    }

    fn value(&self, at: usize, seen: &mut HashSet<u32>, found: &mut Vec<Held>) {
        let Some(insn) = self.nodes.get(at).and_then(Node::insn) else { return };
        let flow = self.flow;
        match &insn.operand {
            Operand::Method(member) => found.extend(flow.member(member, "", descriptor::returns(&member.desc))),
            Operand::Field(member) => found.extend(flow.member(member, ":", &member.desc)),
            Operand::Type(name) if matches!(insn.opcode, opcodes::NEW | opcodes::CHECKCAST) => {
                found.extend(flow.held(&format!("L{name};")));
            }
            Operand::Var(slot) if insn.opcode == opcodes::ALOAD => {
                let parameter = self.slots.iter().find(|(at, _)| *at == usize::from(*slot));
                found.extend(parameter.and_then(|(_, desc)| flow.held(desc)));
                self.values(self.frames.local(at).unwrap_or_default(), seen, found);
            }
            _ if matches!(insn.opcode, opcodes::ASTORE | opcodes::DUP..=opcodes::SWAP) => {
                let size = self.frames.stack_size(at);
                let copied = if insn.opcode == opcodes::ASTORE || insn.opcode == opcodes::DUP { 1 } else { 4 };
                for position in size.saturating_sub(copied)..size {
                    self.values(self.frames.stack(at, position), seen, found);
                }
            }
            _ => {}
        }
    }

    fn instruction(&self, at: usize, insn: &Insn, returned: &str, escaped: &mut HashSet<Symbol>) {
        match &insn.operand {
            Operand::Method(member) => self.call(at, insn, member, escaped),
            Operand::Dynamic(call) => self.dynamic(at, call, escaped),
            Operand::Field(member) if matches!(insn.opcode, opcodes::PUTFIELD | opcodes::PUTSTATIC) => {
                self.leaves(at, 0, &member.desc, escaped);
            }
            Operand::Type(name) if insn.opcode == opcodes::CHECKCAST => {
                self.leaves(at, 0, &if name.starts_with('[') { name.to_string() } else { format!("L{name};") }, escaped);
            }
            _ if insn.opcode == opcodes::AASTORE => self.leaves(at, 0, "", escaped),
            _ if insn.opcode == opcodes::ARETURN => self.leaves(at, 0, returned, escaped),
            _ => {}
        }
    }

    fn leaves(&self, at: usize, below_top: usize, desc: &str, escaped: &mut HashSet<Symbol>) {
        for held in self.stack(at, below_top).into_iter().filter(|held| !self.flow.keeps_type(held, desc)) {
            escaped.extend(held.types);
        }
    }

    fn call(&self, at: usize, insn: &Insn, member: &Member, escaped: &mut HashSet<Symbol>) {
        if checks_null(&member.owner, &member.name) {
            return;
        }
        let arguments = descriptor::arguments(&member.desc);
        for (position, desc) in arguments.iter().enumerate() {
            self.leaves(at, arguments.len() - 1 - position, desc, escaped);
        }
        if insn.opcode != opcodes::INVOKESTATIC && HANDS_OUT_THE_OBJECT.contains(&&*member.name) {
            self.leaves(at, arguments.len(), "", escaped);
        }
    }

    fn dynamic(&self, at: usize, call: &InvokeDynamic, escaped: &mut HashSet<Symbol>) {
        match &*call.bootstrap.member.owner {
            LAMBDA_FACTORY => {
                for argument in &call.arguments {
                    if let Const::Handle(handle) = argument {
                        let desc = &handle.member.desc;
                        let given = self.flow.member(&handle.member, "", descriptor::returns(desc));
                        escaped.extend(given.into_iter().flat_map(|held| held.types));
                    }
                }
            }
            RECORD_METHODS => {}
            _ => {
                for position in 0..descriptor::argument_count(&call.desc) {
                    self.leaves(at, position, "", escaped);
                }
            }
        }
    }
}
