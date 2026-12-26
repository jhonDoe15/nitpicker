//! The conditions known inside a transaction, so that the branches not taken are left out: a `boolean` parameter
//! a call fixes, as a dry run does, and the question whether a transaction is active.
use crate::java::bytecode::code::opcodes::{IFEQ, IFNE};
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::fixed::int_constant;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::reach::reach;

const SYNCHRONIZATION: &str = "org/springframework/transaction/support/TransactionSynchronizationManager";
const ACTIVE: &[&str] = &["isSynchronizationActive", "isActualTransactionActive"];

/// The fixed parameters of a method, by slot.
pub type Fixed = Vec<(u32, i32)>;

fn constant(flow: &MethodFlow, fixed: &Fixed, value: Option<Sources<'_>>) -> Option<i32> {
    let found = Origins::new(flow).identity(value);
    match (found.terminals.items(), found.parameters.items()) {
        ([single], []) if asks_if_active(flow, *single as usize) => Some(1),
        ([single], []) => int_constant(flow, *single as usize),
        ([], [slot]) => fixed.iter().find(|(known, _)| known == slot).map(|(_, value)| *value),
        _ => None,
    }
}

pub fn asks_if_active(flow: &MethodFlow, at: usize) -> bool {
    flow.call(at)
        .is_some_and(|call| &*call.owner == SYNCHRONIZATION && ACTIVE.contains(&&*call.name))
}

/// What the call at the node fixes in the method it runs.
pub fn passed(flow: &MethodFlow, at: usize, body: &MethodFlow, fixed: &Fixed) -> Fixed {
    let kinds = descriptor::arguments(&body.def().desc);
    let booleans = kinds.iter().enumerate().filter(|(_, kind)| **kind == "Z");
    booleans
        .filter_map(|(position, _)| {
            Some((
                body.parameter_slot(position),
                constant(flow, fixed, flow.argument(at, position))?,
            ))
        })
        .collect()
}

/// Which nodes can run inside a transaction with the fixed parameters.
pub fn live(flow: &MethodFlow, fixed: &Fixed) -> Vec<bool> {
    if fixed.is_empty() && !(0..flow.len()).any(|at| asks_if_active(flow, at)) {
        return vec![true; flow.len()];
    }
    reach(flow, &|at| {
        let jumps_on_zero = match () {
            () if flow.is(at, IFEQ) => true,
            () if flow.is(at, IFNE) => false,
            () => return None,
        };
        let value = constant(flow, fixed, flow.operands(at).first().copied())?;
        Some((value == 0) == jumps_on_zero)
    })
}
