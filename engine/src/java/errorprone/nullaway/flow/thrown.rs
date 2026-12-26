//! Which exceptions a step can throw.
use super::super::{Flow, strip};
use crate::java::flow::exceptions::{NULL_POINTER, divides_integers, thrown_by_call, thrown_by_statement, unchecked};
use tree_sitter::Node;

impl<'a, 't> Flow<'a, 't> {
    /// The exception types a step can throw, as the Checker Framework's flow graph has them: declared
    /// exceptions and the unchecked roots for a call, a null pointer exception for a dereference.
    pub fn thrown(&self, node: Node) -> Vec<String> {
        // Array creation, integral division, unboxing and array access carry the unchecked roots in the
        // Checker Framework's graph, so a handler for `Error` or `Throwable` is live after them.
        if node.kind() == "array_creation_expression"
            || divides_integers(self.context.resolver, node)
            || self.unboxed_place(node)
        {
            return unchecked();
        }
        match node.kind() {
            "method_invocation" | "object_creation_expression" | "explicit_constructor_invocation" => {
                thrown_by_call(self.context.resolver, node)
            }
            // A read through `this` cannot throw.
            "field_access"
                if !self.fixed(node, self.field(node))
                    && node
                        .child_by_field_name("object")
                        .is_none_or(|object| strip(object).kind() != "this") =>
            {
                vec![NULL_POINTER.to_string()]
            }
            "array_access" => {
                let out_of_bounds = "java.lang.ArrayIndexOutOfBoundsException".to_string();
                let mut all = vec![NULL_POINTER.to_string(), out_of_bounds];
                all.extend(unchecked());
                all
            }
            "cast_expression" => vec!["java.lang.ClassCastException".to_string()],
            "throw_statement" => vec![thrown_by_statement(self.context.resolver, node)],
            _ => Vec::new(),
        }
    }
}
