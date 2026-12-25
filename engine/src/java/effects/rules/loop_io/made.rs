use super::pure::pure_library;
use crate::java::bytecode::class::ClassFile;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{
    ACONST_NULL, GETFIELD, GETSTATIC, INVOKESTATIC, LDC, NEW, PUTFIELD, PUTSTATIC,
};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::index::{ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE, ACC_PRIVATE};
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use std::collections::HashSet;
use std::sync::Arc;

const ALWAYS_IN_MEMORY: &[&str] = &[
    "java/lang/CharSequence",
    "java/lang/Comparable",
    "java/lang/Enum",
    "java/lang/Number",
    "java/util/Map$Entry",
];

pub struct Reading<'a> {
    program: &'a Program,
    fields: HashSet<(Arc<str>, Arc<str>)>,
    values: HashSet<(usize, usize)>,
    in_field: bool,
}

impl<'a> Reading<'a> {
    pub fn new(program: &'a Program) -> Reading<'a> {
        Reading {
            program,
            fields: HashSet::new(),
            values: HashSet::new(),
            in_field: false,
        }
    }

    pub fn receiver_free(&self, target: &Member) -> bool {
        !pure_library(&target.owner) || !self.replaceable(&target.owner)
    }

    pub fn in_memory(&mut self, flow: &MethodFlow, at: usize) -> bool {
        let Some(call) = flow.call(at) else { return false };
        let fixed = flow.is(at, INVOKESTATIC) || !self.replaceable(&call.owner);
        let receiver = fixed || self.made(flow, flow.receiver(at));
        receiver && self.given_in_memory(flow, at, call)
    }

    fn given_in_memory(&mut self, flow: &MethodFlow, at: usize, call: &Member) -> bool {
        descriptor::arguments(&call.desc)
            .iter()
            .enumerate()
            .all(|(position, kind)| {
                let replaceable = descriptor::object_name(kind).is_some_and(|name| self.replaceable(name));
                !replaceable || self.made(flow, flow.argument(at, position))
            })
    }

    fn replaceable(&self, name: &str) -> bool {
        let header = self.program.index.header(name);
        let open = header
            .class()
            .is_none_or(|class| class.access & (ACC_INTERFACE | ACC_ABSTRACT) != 0);
        open && !ALWAYS_IN_MEMORY.contains(&name)
    }

    fn made(&mut self, flow: &MethodFlow, value: Option<Sources<'_>>) -> bool {
        let found = Origins::new(flow).identity(value);
        let parameters = descriptor::argument_count(&flow.def().desc);
        let passed = (0..parameters).any(|at| found.slots.contains(flow.parameter_slot(at)));
        let terminals = found.terminals.items();
        !passed && !terminals.is_empty() && terminals.iter().all(|at| self.source(flow, *at as usize))
    }

    fn source(&mut self, flow: &MethodFlow, at: usize) -> bool {
        let Some(insn) = flow.insn(at) else { return false };
        if !self.values.insert((flow.id, at)) {
            return true;
        }
        match &insn.operand {
            Operand::Type(name) => insn.opcode == NEW && pure_library(name) && self.constructed(flow, at),
            Operand::Method(call) => {
                let typed = descriptor::returns(&call.desc) != "Ljava/lang/Object;";
                typed && pure_library(&call.owner) && self.in_memory(flow, at)
            }
            Operand::Dynamic(_) => !self.in_field,
            Operand::Field(field) if insn.opcode == GETSTATIC && pure_library(&field.owner) => true,
            Operand::Field(field) => {
                let outer = std::mem::replace(&mut self.in_field, true);
                let kept = matches!(insn.opcode, GETFIELD | GETSTATIC) && self.field(field);
                self.in_field = outer;
                kept
            }
            _ => matches!(insn.opcode, ACONST_NULL | LDC),
        }
    }

    fn constructed(&mut self, flow: &MethodFlow, at: usize) -> bool {
        let made_here = |init: usize| {
            Origins::new(flow)
                .identity(flow.receiver(init))
                .terminals
                .contains(at as u32)
        };
        (at..flow.len()).all(|init| match flow.call(init) {
            Some(call) if &*call.name == "<init>" && made_here(init) => self.given_in_memory(flow, init, call),
            _ => true,
        })
    }

    fn field(&mut self, field: &Member) -> bool {
        let Some(owner) = self.program.index.node(&field.owner) else {
            return false;
        };
        if !stored_only_by_its_class(&owner.class, field) {
            return false;
        }
        if !self.fields.insert((field.owner.clone(), field.name.clone())) {
            return true;
        }
        let home = top(&field.owner);
        let program = self.program;
        let mut stores = 0;
        let classes = program
            .index
            .project_classes()
            .iter()
            .filter(|class| top(&class.class.name) == home);
        for (class, method) in classes.flat_map(methods) {
            let flow = program.flow(class, method);
            for at in (0..flow.len()).filter(|at| stores_to(&flow, *at, field)) {
                stores += 1;
                if !flow.analyzed() || !self.made(&flow, flow.operands(at).last().copied()) {
                    return false;
                }
            }
        }
        stores > 0
    }
}

fn top(name: &str) -> &str {
    name.split('$').next().unwrap_or(name)
}

fn methods(class: &Arc<Loaded>) -> impl Iterator<Item = (&Arc<Loaded>, usize)> {
    (0..class.class.methods.len()).map(move |method| (class, method))
}

fn stored_only_by_its_class(class: &ClassFile, field: &Member) -> bool {
    class.fields.iter().any(|known| {
        let closed = known.access & (ACC_PRIVATE | ACC_FINAL) != 0;
        known.name == field.name && closed && known.visible_annotations.is_empty()
    })
}

fn stores_to(flow: &MethodFlow, at: usize, field: &Member) -> bool {
    let stores = flow.is(at, PUTFIELD) || flow.is(at, PUTSTATIC);
    stores
        && flow
            .field(at)
            .is_some_and(|found| found.owner == field.owner && found.name == field.name)
}
