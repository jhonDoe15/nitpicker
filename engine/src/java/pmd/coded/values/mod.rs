//! Ports of PMD rules written in Java about what a variable holds over its life.
mod capacity;
mod immutable;
mod premature;

use super::Port;

pub fn port(class: &str) -> Option<Port> {
    Some(match class {
        "ImmutableFieldRule" => immutable::immutable_field,
        "InsufficientStringBufferDeclarationRule" => capacity::insufficient_string_buffer_declaration,
        "PrematureDeclarationRule" => premature::premature_declaration,
        _ => return None,
    })
}
