//! What the code says about a value: whether a caller may have given it, which parameter it is and what is written
//! on that parameter.
use crate::java::bytecode::annotations::Annotation;
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::{Identity, Origins};

/// Whether the value is, on some path, what the caller passed, also through a parameter that is set again.
pub(super) fn may_be_given(flow: &MethodFlow, identity: &Identity) -> bool {
    let first = flow.parameter_slot(0);
    let end = flow.parameter_slot(descriptor::argument_count(&flow.def().desc));
    !identity.parameters.is_empty() || identity.slots.items().iter().any(|slot| (first..end).contains(slot))
}

/// The position of the one parameter the value is and nothing else.
pub(super) fn parameter(flow: &MethodFlow, value: Option<Sources<'_>>) -> Option<usize> {
    let identity = Origins::new(flow).identity(value);
    let [slot] = identity.parameters.items() else {
        return None;
    };
    let count = descriptor::argument_count(&flow.def().desc);
    let position = (0..count).find(|position| flow.parameter_slot(*position) == *slot);
    position.filter(|_| identity.terminals.is_empty())
}

pub(super) fn annotations(flow: &MethodFlow, position: usize) -> impl Iterator<Item = &Annotation> {
    let def = flow.def();
    let visible = def.visible_parameter_annotations.get(position).into_iter().flatten();
    visible.chain(def.invisible_parameter_annotations.get(position).into_iter().flatten())
}
