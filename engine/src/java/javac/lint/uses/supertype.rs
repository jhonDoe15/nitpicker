//! A class named as a generic supertype, or as its qualifier, which javac checks for deprecation twice.
use crate::engine::source::parent;
use tree_sitter::Node;

/// The class named with type arguments in an `extends` or `implements` clause.
pub fn generic(name: Node) -> bool {
    let mut current = name;
    while let Some(holder) =
        parent(current).filter(|holder| matches!(holder.kind(), "scoped_type_identifier" | "annotated_type"))
    {
        current = holder;
    }
    let Some(generic) = parent(current)
        .filter(|holder| holder.kind() == "generic_type" && holder.named_child(0) == Some(current))
    else {
        return false;
    };
    let written = parent(generic).filter(|holder| holder.kind() == "annotated_type");
    parent(written.unwrap_or(generic)).is_some_and(|clause| {
        clause.kind() == "superclass"
            || clause.kind() == "type_list"
                && parent(clause).is_some_and(|of| matches!(of.kind(), "super_interfaces" | "extends_interfaces"))
    })
}
