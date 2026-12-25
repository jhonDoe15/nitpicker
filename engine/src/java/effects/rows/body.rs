//! `rows/Body.java`: whether a loop body only calls setters on its element or only deletes it through a
//! repository, and nothing else.
use super::accessor;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ASTORE, ISTORE};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::{self, Origins};
use crate::java::effects::flow::program::Program;
use std::collections::HashSet;

const BOXES: &[&str] = &[
    "java/lang/Integer",
    "java/lang/Long",
    "java/lang/Boolean",
    "java/lang/Double",
    "java/lang/Short",
    "java/lang/Byte",
    "java/lang/Character",
    "java/lang/Float",
];

/// `Body.Result`: whether the body deletes (the Java pass also keeps the setters' entity, which no rule reads).
pub struct Result {
    pub deletes: bool,
}

fn written(flow: &MethodFlow, from: usize, to: usize) -> HashSet<u32> {
    let mut slots = HashSet::new();
    for index in from..=to.min(flow.len().saturating_sub(1)) {
        let Some(insn) = flow.insn(index) else { continue };
        match insn.operand {
            Operand::Iinc { var, .. } => {
                slots.insert(u32::from(var));
            }
            Operand::Var(var) if (ISTORE..=ASTORE).contains(&insn.opcode) => {
                slots.insert(u32::from(var));
            }
            _ => {}
        }
    }
    slots
}

fn tolerated(program: &Program, call: &Member) -> bool {
    call.owner.starts_with("kotlin/jvm/internal/")
        || (&*call.name == "valueOf" && BOXES.contains(&&*call.owner))
        || ((&*call.name == "hasNext" || &*call.name == "next")
            && program.index.is_subtype(&call.owner, "java/util/Iterator"))
}

/// `Body.inspect` over the nodes `from` to `to`; `element` tells the nodes that give the element.
pub fn inspect(
    program: &Program,
    flow: &MethodFlow,
    from: usize,
    to: usize,
    element: &dyn Fn(usize) -> bool,
) -> Option<Result> {
    let origins = Origins::new(flow);
    let written = written(flow, from, to);
    let dependent = |at: usize| {
        element(at) || (origins::is_load(flow, at) && flow.var(at).is_some_and(|slot| written.contains(&slot)))
    };
    let (mut deletes, mut sets) = (false, false);
    for index in from..=to {
        if index >= flow.len() {
            break;
        }
        let Some(call) = flow.call(index).filter(|call| !tolerated(program, call)) else {
            continue;
        };
        let receiver = flow.receiver(index);
        let setter = accessor(&call.name, &["set"])
            && receiver.is_some()
            && origins.depends_on(receiver, element)
            && independent(flow, &origins, index, call, &dependent);
        let delete = &*call.name == "delete"
            && program.kinds.is_repository(&call.owner)
            && descriptor::argument_count(&call.desc) == 1
            && origins.depends_on(flow.argument(index, 0), element);
        if !setter && !delete {
            return None;
        }
        deletes |= delete;
        sets |= setter;
    }
    (sets != deletes).then_some(Result { deletes })
}

fn independent(
    flow: &MethodFlow,
    origins: &Origins,
    index: usize,
    call: &Member,
    element: &dyn Fn(usize) -> bool,
) -> bool {
    (0..descriptor::argument_count(&call.desc))
        .all(|position| !origins.depends_on(flow.argument(index, position), element))
}
