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
    container: bool,
}

struct Body<'a> {
    flow: &'a Flow<'a>,
    gives: bool,
    nodes: &'a [Node],
    frames: Frames,
    slots: Vec<(usize, String)>,
}

fn key(member: &Member, separator: &str) -> String {
    format!("{}#{}{separator}{}", member.owner, member.name, member.desc)
}

fn holds_items(name: &str) -> bool {
    name.starts_with("java/util/") || name.starts_with("[L")
}

fn passes_items(member: &Member) -> bool {
    let returned = descriptor::object_name(descriptor::returns(&member.desc)).unwrap_or_default();
    let mapped = member.name.starts_with("map") || &*member.name == "flatMap";
    holds_items(&member.owner)
        && !mapped
        && (returned == "java/lang/Object" || holds_items(returned))
        && !matches!(&*member.name, "keySet" | "getKey")
}

impl Flow<'_> {
    fn is_item(&self, held: &Held, name: &str) -> bool {
        self.view.index.names.find(name).is_some_and(|name| {
            held.types.contains(&name) || held.types.iter().any(|held| self.view.ancestors(*held).contains(&name))
        })
    }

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
        let gives = self
            .shapes
            .containers
            .contains_key(&format!("{}#{}{}", class.name, method.name, method.desc));
        let slots = parameter_slots(&class.name, method);
        let body = Body {
            flow: self,
            gives,
            nodes: &code.nodes,
            frames,
            slots,
        };
        for (at, insn) in code
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(at, node)| Some((at, node.insn()?)))
        {
            if body.frames.reached(at) {
                body.instruction(at, insn, descriptor::returns(&method.desc), escaped);
            }
        }
    }

    fn held(&self, desc: &str) -> Option<Held> {
        let name = self.view.index.names.find(descriptor::object_name(desc)?)?;
        self.tracked.contains(&name).then(|| Held {
            desc: desc.to_string(),
            types: vec![name],
            container: false,
        })
    }

    fn member(&self, member: &Member, separator: &str, desc: &str) -> Option<Held> {
        self.held(desc).or_else(|| {
            let types = self.shapes.containers.get(&key(member, separator))?;
            Some(Held {
                desc: desc.to_string(),
                types: types.iter().copied().collect(),
                container: true,
            })
        })
    }

    fn keeps_type(&self, held: &Held, desc: &str) -> bool {
        if held.container {
            return false;
        }
        if held.desc == desc {
            return true;
        }
        let Some(wanted) = descriptor::object_name(desc) else {
            return false;
        };
        let known = self
            .view
            .index
            .names
            .find(wanted)
            .filter(|_| !ANYTHING.contains(&wanted));
        let Some(symbol) = known else { return false };
        let carried = held.types.iter().all(|name| !self.shapes.types.contains_key(name));
        (carried || self.tracked.contains(&symbol))
            && held
                .types
                .iter()
                .all(|name| self.view.ancestors(*name).contains(&symbol))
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
    fn stack(&self, at: usize, below_top: usize, seen: &mut HashSet<u32>) -> Vec<Held> {
        let size = self.frames.stack_size(at);
        let mut found = Vec::new();
        if let Some(position) = size.checked_sub(below_top + 1) {
            self.values(self.frames.stack(at, position), seen, &mut found);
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
        let Some(insn) = self.nodes.get(at).and_then(Node::insn) else {
            return;
        };
        let flow = self.flow;
        match &insn.operand {
            Operand::Method(member) => {
                let returned = descriptor::returns(&member.desc);
                match flow.member(member, "", returned) {
                    Some(held) => found.push(held),
                    None if insn.opcode != opcodes::INVOKESTATIC && passes_items(member) => {
                        let receiver = self.stack(at, descriptor::argument_count(&member.desc), seen);
                        let items = receiver.into_iter().filter(|held| held.container);
                        found.extend(items.map(|held| Held {
                            desc: returned.to_string(),
                            ..held
                        }));
                    }
                    None => {}
                }
            }
            _ if insn.opcode == opcodes::AALOAD => {
                let items = self.stack(at, 1, seen).into_iter().filter(|held| held.container);
                found.extend(items.map(
                    |held| match held.desc.strip_prefix('[').and_then(|item| flow.held(item)) {
                        Some(item) => item,
                        None => held,
                    },
                ));
            }
            Operand::Type(name) if insn.opcode == opcodes::CHECKCAST && holds_items(name) => {
                found.extend(self.stack(at, 0, seen).into_iter().filter(|held| held.container));
            }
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
                let copied = if insn.opcode == opcodes::ASTORE || insn.opcode == opcodes::DUP {
                    1
                } else {
                    4
                };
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
                let mut held = self.stack(at, 0, &mut HashSet::new());
                held.retain(|held| !held.container || !(holds_items(name) || self.flow.is_item(held, name)));
                let desc = if name.starts_with('[') {
                    name.to_string()
                } else {
                    format!("L{name};")
                };
                self.lost(held, &desc, escaped);
            }
            _ if insn.opcode == opcodes::AASTORE => self.leaves(at, 0, "", escaped),
            _ if insn.opcode == opcodes::ARETURN && self.gives => {}
            _ if insn.opcode == opcodes::ARETURN => self.leaves(at, 0, returned, escaped),
            _ => {}
        }
    }

    fn leaves(&self, at: usize, below_top: usize, desc: &str, escaped: &mut HashSet<Symbol>) {
        self.lost(self.stack(at, below_top, &mut HashSet::new()), desc, escaped);
    }

    fn lost(&self, found: Vec<Held>, desc: &str, escaped: &mut HashSet<Symbol>) {
        for held in found.into_iter().filter(|held| !self.flow.keeps_type(held, desc)) {
            escaped.extend(held.types);
        }
    }

    fn top_is_container(&self, at: usize) -> bool {
        self.stack(at, 0, &mut HashSet::new()).iter().any(|held| held.container)
    }

    fn call(&self, at: usize, insn: &Insn, member: &Member, escaped: &mut HashSet<Symbol>) {
        let checked = descriptor::returns(&member.desc).len() == 1 || !self.top_is_container(at);
        if checked && checks_null(&member.owner, &member.name) {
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
                let taken = call.arguments.iter().rev().find_map(|argument| match argument {
                    Const::MethodType(desc) => Some(descriptor::arguments(desc)),
                    _ => None,
                });
                for argument in &call.arguments {
                    if let Const::Handle(handle) = argument {
                        let read = format!("L{};{}", handle.member.owner, handle.member.desc);
                        let items = taken.iter().flatten().filter(|item| !read.contains(&***item));
                        escaped.extend(
                            items
                                .filter_map(|item| self.flow.held(item))
                                .flat_map(|held| held.types),
                        );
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
