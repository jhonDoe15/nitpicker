use crate::rust::bindings::{Binding, Bindings};
use crate::rust::rules::support::{View, outer_function};

pub fn same(view: &View, bindings: &Bindings, read: u32, held: &Binding) -> bool {
    view.kind(read) == "identifier" && bindings.resolve(read).is_some_and(|binding| binding.node == held.node)
}

pub fn last(view: &View, bindings: &Bindings, name: u32) -> Option<u32> {
    let held = bindings.resolve(name)?;
    let within = outer_function(view, held.holder)?;
    let start = view.nodes[name as usize].start;
    let before = view
        .below(within)
        .skip_while(|node| *node <= held.holder)
        .take_while(|node| *node < name);
    let assigned = before.filter(|node| {
        view.kind(*node) == "assignment_expression"
            && view.nodes[*node as usize].end <= start
            && view
                .field(*node, "left")
                .is_some_and(|left| same(view, bindings, left, held))
    });
    assigned.last()
}
