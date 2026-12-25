//! The `null`, `true` and `false` a call passes to a method that tests the parameter: the branch the test skips
//! does not run for that call, so its I/O is not an effect of the call. A literal is followed through overloads
//! that pass the parameter on unchanged. Only a value straight from the literal counts (not one through a local,
//! where a store on one path would look like the only value), and only a test of a parameter nothing reassigns.
use crate::java::bytecode::code::opcodes::{ACONST_NULL, ICONST_0, ICONST_5, ICONST_M1, IFEQ, IFNE, IFNONNULL, IFNULL};
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::{Identity, Origins};

/// A literal argument: `null`, or an `int` constant (`false` and `true` are 0 and 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Literal {
    Null,
    Int(i32),
}

/// The parameters of a method that its caller fixed, by local slot.
pub type Fixed = Vec<(u32, Literal)>;

/// The literal a value is: a constant pushed right there, or a parameter of `flow` that `fixed` holds.
fn literal(flow: &MethodFlow, value: Option<Sources<'_>>, fixed: &[(u32, Literal)]) -> Option<Literal> {
    let identity = Origins::new(flow).identity(Some(value?));
    if identity.terminals.is_empty() {
        let slot = parameter(flow, &identity)?;
        return fixed
            .iter()
            .find(|(fixed, _)| *fixed == slot)
            .map(|(_, literal)| *literal);
    }
    if !identity.slots.is_empty() {
        return None;
    }
    let constant = |at: &u32| match flow.opcode(*at as usize) {
        opcode if opcode == i32::from(ACONST_NULL) => Some(Literal::Null),
        opcode if (i32::from(ICONST_M1)..=i32::from(ICONST_5)).contains(&opcode) => {
            Some(Literal::Int(opcode - i32::from(ICONST_0)))
        }
        _ => None,
    };
    let mut found = identity.terminals.items().iter().map(constant);
    let first = found.next().flatten()?;
    found.all(|other| other == Some(first)).then_some(first)
}

/// The one parameter a value with no other origin is, when no parameter it passed through was set in the method: a
/// parameter set on one path only shows as the value set there, and the caller's own value on the other path would be
/// lost (`if (swap) hint = other;` is not `other`).
fn parameter(flow: &MethodFlow, identity: &Identity) -> Option<u32> {
    let [slot] = identity.parameters.items() else {
        return None;
    };
    let parameters = flow.parameter_slot(descriptor::argument_count(&flow.def().desc));
    let set = |at: &u32| *at < parameters && at != slot;
    (!identity.slots.items().iter().any(set)).then_some(*slot)
}

/// The literals the call at `index` passes, by the callee's parameter position.
pub fn passed(flow: &MethodFlow, index: usize, desc: &str, fixed: &[(u32, Literal)]) -> Vec<(usize, Literal)> {
    let given = |position: usize| literal(flow, flow.argument(index, position), fixed).map(|found| (position, found));
    (0..descriptor::argument_count(desc)).filter_map(given).collect()
}

/// Whether the conditional jump at `index` always jumps (`Some(true)`) or never does (`Some(false)`) when the
/// parameters in `fixed` hold their literals.
pub fn decide(flow: &MethodFlow, index: usize, fixed: &[(u32, Literal)]) -> Option<bool> {
    let opcode = u8::try_from(flow.opcode(index)).ok()?;
    if ![IFNULL, IFNONNULL, IFEQ, IFNE].contains(&opcode) {
        return None;
    }
    let operands = flow.operands(index);
    let identity = Origins::new(flow).identity(operands.first().copied());
    if !identity.terminals.is_empty() {
        return None;
    }
    let slot = parameter(flow, &identity)?;
    let (_, tested) = fixed.iter().find(|(fixed, _)| *fixed == slot)?;
    match (opcode, tested) {
        (IFNULL, Literal::Null) => Some(true),
        (IFNONNULL, Literal::Null) => Some(false),
        (IFEQ, Literal::Int(value)) => Some(*value == 0),
        (IFNE, Literal::Int(value)) => Some(*value != 0),
        _ => None,
    }
}
