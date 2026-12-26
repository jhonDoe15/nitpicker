//! Which exceptions a step can throw and the handlers they reach, as the Checker Framework's flow graph has them.
use super::cfg::Catch;
use crate::engine::source::named_children;
use crate::java::types::model::Type;
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

pub const NULL_POINTER: &str = "java.lang.NullPointerException";

pub fn unchecked() -> Vec<String> {
    vec!["java.lang.RuntimeException".to_string(), "java.lang.Error".to_string()]
}

pub fn divides_integers(resolver: &Resolver, node: Node) -> bool {
    let is_whole = |kind: Type| matches!(kind.name().as_str(), "int" | "long" | "short" | "byte" | "char");
    node.kind() == "binary_expression"
        && node
            .child_by_field_name("operator")
            .is_some_and(|operator| matches!(operator.kind(), "/" | "%"))
        && resolver.type_of(node).is_some_and(is_whole)
}

/// The exceptions a method or constructor declares, and the unchecked ones.
pub fn thrown_by_call(resolver: &Resolver, node: Node) -> Vec<String> {
    let named = |kind: &Type| match kind {
        Type::Class(name, _) if name != "?" => Some(name.clone()),
        _ => None,
    };
    let mut all: Vec<String> = match resolver.call_formals(node) {
        Some((call, _)) => call.method.throws.iter().filter_map(named).collect(),
        None => Vec::new(),
    };
    all.extend(unchecked());
    all
}

pub fn thrown_by_statement(resolver: &Resolver, node: Node) -> String {
    let value = named_children(node)
        .into_iter()
        .find(|part| !part.kind().ends_with("comment"));
    let kind = value.and_then(|value| resolver.type_of(value));
    kind.map_or_else(|| "java.lang.Throwable".to_string(), |kind| kind.name())
}

/// Whether a handler catches an exception.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Caught {
    Never,
    Maybe,
    Surely,
}

fn caught(resolver: &Resolver, handler: &Catch, exception: &str) -> Caught {
    let by_type = |written: &Node| {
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

/// The handler blocks an exception of one of these types can reach: in each enclosing `try`, a handler that surely
/// catches it ends the search, one that may catch it does not.
pub fn landings(resolver: &Resolver, frames: &[Vec<Catch>], thrown: &[String]) -> Vec<usize> {
    let mut found = Vec::new();
    for exception in thrown {
        for handler in frames.iter().flatten() {
            let caught = caught(resolver, handler, exception);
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
