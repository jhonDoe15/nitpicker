use crate::java::bytecode::code::opcodes::{AASTORE, ANEWARRAY};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;

const OBJECTS: &str = "java/util/Objects";
const ONE_OBJECT: &str = "(Ljava/lang/Object;)";

pub(super) fn reads_argument(owner: &str, name: &str, desc: &str) -> bool {
    match name {
        "equals" => owner == OBJECTS || desc == "(Ljava/lang/Object;)Z" && java_object(owner),
        "hash" | "hashCode" | "toString" => owner == OBJECTS,
        "valueOf" => owner == "java/lang/String" && desc.starts_with(ONE_OBJECT),
        "append" => owner == "java/lang/StringBuilder" && desc.starts_with(ONE_OBJECT),
        _ => false,
    }
}

fn java_object(owner: &str) -> bool {
    owner == "java/lang/Object" || owner.starts_with("java/util/")
}

pub(super) fn hashed(flow: &MethodFlow, at: usize) -> bool {
    if !flow.is(at, AASTORE) {
        return false;
    }
    let origins = Origins::new(flow);
    let array = origins.identity(flow.operands(at).first().copied()).terminals;
    !array.items().is_empty()
        && array.items().iter().all(|made| flow.is(*made as usize, ANEWARRAY))
        && (0..flow.len()).all(|used| {
            let operands = flow.operands(used);
            let holding = operands.iter().position(|operand| {
                let identity = origins.identity(Some(*operand));
                array.items().iter().any(|made| identity.terminals.contains(*made))
            });
            holding.is_none_or(|position| position == 0 && (flow.is(used, AASTORE) || hashes(flow, used)))
        })
}

fn hashes(flow: &MethodFlow, at: usize) -> bool {
    flow.call(at)
        .is_some_and(|call| &*call.owner == OBJECTS && &*call.name == "hash")
}
