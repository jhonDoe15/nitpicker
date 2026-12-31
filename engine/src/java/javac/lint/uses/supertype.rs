//! A class named as a generic supertype, which javac checks for deprecation twice.
use crate::engine::source::parent;
use tree_sitter::Node;

/// The class named with type arguments in an `extends` or `implements` clause.
pub fn generic(name: Node) -> bool {
    let Some(generic) = parent(name).filter(|holder| holder.kind() == "generic_type" && holder.named_child(0) == Some(name))
    else {
        return false;
    };
    parent(generic).is_some_and(|clause| {
        clause.kind() == "superclass"
            || clause.kind() == "type_list"
                && parent(clause)
                    .is_some_and(|of| matches!(of.kind(), "super_interfaces" | "extends_interfaces"))
    })
}
