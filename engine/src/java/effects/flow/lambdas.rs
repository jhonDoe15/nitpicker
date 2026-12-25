//! `flow/Lambdas.java`: the places where a method makes a function object (a lambda or method reference through
//! `LambdaMetafactory`, an anonymous class, a Kotlin `INSTANCE` object of one) and the call that takes it.
use super::method::MethodFlow;
use super::origins::Origins;
use super::program::Program;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{GETSTATIC, INVOKESTATIC, NEW};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::classes::index::ACC_SYNTHETIC;
use std::rc::Rc;
use std::sync::Arc;

/// `Lambdas.Use`. `reference` is the method a method reference names when it has no body in the project;
/// `consumer` and `argument` are the call that takes the object and its argument position, or `None`.
pub struct Use {
    pub index: usize,
    pub reference: Option<Arc<Member>>,
    pub bodies: Vec<Rc<MethodFlow>>,
    pub consumer: Option<usize>,
    pub argument: usize,
    pub captured: usize,
}

pub(super) const FACTORY: &str = "java/lang/invoke/LambdaMetafactory";

fn consumer(flow: &MethodFlow, created: usize) -> (Option<usize>, usize) {
    if !flow.analyzed() {
        return (None, 0);
    }
    let origins = Origins::new(flow);
    for index in created + 1..flow.len() {
        if flow.call(index).is_none() {
            continue;
        }
        let operands = flow.operands(index);
        let offset = usize::from(!flow.is(index, INVOKESTATIC));
        for position in offset..operands.len() {
            if origins
                .identity(Some(operands[position]))
                .terminals
                .contains(created as u32)
            {
                return (Some(index), position - offset);
            }
        }
    }
    (None, 0)
}

fn anonymous_type<'a>(program: &Program, flow: &'a MethodFlow, index: usize) -> Option<&'a str> {
    let insn = flow.insn(index)?;
    let kind: &str = match &insn.operand {
        Operand::Type(desc) if insn.opcode == NEW => desc,
        Operand::Field(field) if insn.opcode == GETSTATIC && &*field.name == "INSTANCE" => &field.owner,
        _ => return None,
    };
    program.anonymous(kind).then_some(kind)
}

fn lambda(program: &Program, flow: &MethodFlow, index: usize, captured: usize, handle: &Arc<Member>) -> Use {
    let (consumer, argument) = consumer(flow, index);
    let target = program.index.declared(&handle.owner, &handle.name, &handle.desc);
    let body = target
        .filter(|(owner, method)| owner.method(*method).access & ACC_SYNTHETIC != 0 || handle.name.contains("lambda$"));
    match body {
        Some((owner, method)) => Use {
            index,
            reference: None,
            bodies: vec![program.flow(&owner, method)],
            consumer,
            argument,
            captured,
        },
        None => Use {
            index,
            reference: Some(handle.clone()),
            bodies: Vec::new(),
            consumer,
            argument,
            captured,
        },
    }
}

/// `Lambdas.of`.
pub(super) fn of(program: &Program, flow: &MethodFlow) -> Vec<Use> {
    let mut uses = Vec::new();
    for index in 0..flow.len() {
        let made = flow
            .dynamic(index)
            .filter(|call| &*call.bootstrap.member.owner == FACTORY);
        if let Some((call, Some(Const::Handle(handle)))) = made.map(|call| (call, call.arguments.get(1))) {
            uses.push(lambda(
                program,
                flow,
                index,
                descriptor::argument_count(&call.desc),
                &handle.member,
            ));
        } else if let Some(node) = anonymous_type(program, flow, index).and_then(|kind| program.index.node(kind)) {
            let (consumer, argument) = consumer(flow, index);
            uses.push(Use {
                index,
                reference: None,
                bodies: program.bodies(node),
                consumer,
                argument,
                captured: 0,
            });
        }
    }
    uses
}
