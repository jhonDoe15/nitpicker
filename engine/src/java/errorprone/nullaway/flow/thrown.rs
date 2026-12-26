//! Which exceptions a step can throw, and the handlers they reach.
use super::super::{Flow, strip};
use crate::engine::source::named_children;
use crate::java::flow::cfg;
use crate::java::types::model::Type;
use tree_sitter::Node;

const NULL_POINTER: &str = "java.lang.NullPointerException";

fn unchecked() -> Vec<String> {
    vec!["java.lang.RuntimeException".to_string(), "java.lang.Error".to_string()]
}

/// Whether a handler catches an exception.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Caught {
    Never,
    Maybe,
    Surely,
}

impl<'a, 't> Flow<'a, 't> {
    /// The exception types a step can throw, as the Checker Framework's flow graph has them: declared
    /// exceptions and the unchecked roots for a call, a null pointer exception for a dereference.
    pub fn thrown(&self, node: Node) -> Vec<String> {
        // Array creation, integral division, unboxing and array access carry the unchecked roots in the
        // Checker Framework's graph, so a handler for `Error` or `Throwable` is live after them.
        if node.kind() == "array_creation_expression" || self.divides_integers(node) || self.unboxed_place(node) {
            return unchecked();
        }
        match node.kind() {
            "method_invocation" | "object_creation_expression" | "explicit_constructor_invocation" => {
                self.thrown_by_call(node)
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
            "throw_statement" => {
                let value = named_children(node)
                    .into_iter()
                    .find(|part| !part.kind().ends_with("comment"));
                let kind = value.and_then(|value| self.context.resolver.type_of(value));
                vec![kind.map_or_else(|| "java.lang.Throwable".to_string(), |kind| kind.name())]
            }
            _ => Vec::new(),
        }
    }

    fn divides_integers(&self, node: Node) -> bool {
        let kind = || self.context.resolver.type_of(node);
        node.kind() == "binary_expression"
            && node
                .child_by_field_name("operator")
                .is_some_and(|operator| matches!(operator.kind(), "/" | "%"))
            && kind().is_some_and(|kind| matches!(kind.name().as_str(), "int" | "long" | "short" | "byte" | "char"))
    }

    fn thrown_by_call(&self, node: Node) -> Vec<String> {
        let named = |kind: &Type| match kind {
            Type::Class(name, _) if name != "?" => Some(name.clone()),
            _ => None,
        };
        let mut all: Vec<String> = match self.context.resolver.call_formals(node) {
            Some((call, _)) => call.method.throws.iter().filter_map(named).collect(),
            None => Vec::new(),
        };
        all.extend(unchecked());
        all
    }

    fn caught(&self, handler: &cfg::Catch<'t>, exception: &str) -> Caught {
        let resolver = self.context.resolver;
        let by_type = |written: &Node<'t>| {
            let Some(caught) = resolver.type_node(*written).map(|kind| kind.name()) else {
                return Caught::Maybe;
            };
            if resolver.index.is_subtype(exception, &caught) {
                Caught::Surely
            } else if resolver.index.is_subtype(&caught, exception) {
                Caught::Maybe
            } else {
                Caught::Never
            }
        };
        handler.types.iter().map(by_type).max().unwrap_or(Caught::Surely)
    }

    /// The handler blocks an exception of one of these types can reach: in each enclosing `try`, a handler
    /// that surely catches it ends the search, one that may catch it does not.
    pub fn landings(&self, frames: &[Vec<cfg::Catch<'t>>], thrown: &[String]) -> Vec<usize> {
        let mut found = Vec::new();
        for exception in thrown {
            for handler in frames.iter().flatten() {
                let caught = self.caught(handler, exception);
                if caught != Caught::Never {
                    found.push(handler.block);
                }
                if caught == Caught::Surely {
                    break;
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }
}
