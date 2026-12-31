//! The types with type arguments SpotBugs knows of a value: from the declared type of a local, parameter or field,
//! laid over the type of the object it holds; from the declared result of a method, its type variables left open; and
//! from the views (`keySet`, `values`, `entrySet`, `iterator`) of a collection known that way. A cast, a `new`, a
//! captured local or a lambda's parameter has none. `known.rs` follows them from one variable to the next.
use super::super::values::Walk;
use crate::engine::source::named_children;
use crate::java::spotbugs::names;
use crate::java::types::expr::{Binding, unwrap};
use crate::java::types::model::Type;
use tree_sitter::Node;

impl<'a> Walk<'_, 'a> {
    /// The type of a value of the erased type `kind`, with its type arguments when SpotBugs knows them.
    pub fn given(&self, node: Node<'a>, kind: Option<&Type>) -> Option<Type> {
        let node = unwrap(node);
        let erased = kind.map(plain);
        if matches!(erased, Some(Type::Variable(_))) {
            return erased;
        }
        let declared = match node.kind() {
            "cast_expression" => {
                let inner = unwrap(node.child_by_field_name("value")?);
                return if self.same_value(node, inner) {
                    self.given(inner, kind)
                } else {
                    erased
                };
            }
            "assignment_expression" => return self.given(node.child_by_field_name("right")?, kind),
            "identifier" if self.hidden_local(node) => None,
            "identifier" | "field_access" => {
                let declared = self.context.resolver.linting().type_of(node);
                if let Some(followed) = self.followed(node, declared.as_ref()) {
                    return Some(followed);
                }
                declared
            }
            "method_invocation" => self.result(node),
            "ternary_expression" => match self.known(node, &(0, None), None) {
                super::known::Known::Typed(kind) => return Some((*kind).clone()),
                _ => None,
            },
            _ => None,
        };
        let (written, arguments) = match declared {
            Some(Type::Class(written, arguments)) => (written, arguments),
            Some(Type::Array(element)) if matches!(*element, Type::Variable(_)) => return Some(Type::Array(element)),
            _ => return erased,
        };
        let index = self.context.resolver.index;
        match erased {
            Some(Type::Class(held, _)) if held != written && !index.is_subtype(&written, &held) => {
                let same = index
                    .get(&held)
                    .is_some_and(|info| info.type_parameters.len() == arguments.len());
                Some(Type::Class(held, if same { arguments } else { Vec::new() }))
            }
            Some(other @ Type::Array(_)) => Some(other),
            _ => Some(Type::Class(written, arguments)),
        }
    }

    /// A local whose type SpotBugs has no type arguments of: a parameter of a lambda, or a local of the code around a
    /// lambda or class, which arrives in a parameter or field javac writes without them.
    fn hidden_local(&self, node: Node<'a>) -> bool {
        let name = self.context.text(node);
        if matches!(self.context.resolver.binding(node, name), Some(Binding::Field(..))) {
            return false;
        }
        let held = self.env.locals.iter().rev().find(|local| &*local.name == name);
        held.is_none_or(|local| local.bare)
    }

    fn result(&self, node: Node<'a>) -> Option<Type> {
        let index = self.context.resolver.index;
        let found = self.context.resolver.resolve_call(node)?;
        let object = node.child_by_field_name("object");
        let view = matches!(
            found.method.name.as_str(),
            "keySet" | "values" | "entrySet" | "iterator"
        ) && found.method.parameters.is_empty();
        if let Some(object) = object.filter(|_| view && found.declaring.starts_with("java.")) {
            let Some(Type::Class(_, arguments)) = self.given(object, Some(&found.receiver)) else {
                return None;
            };
            let entry = |arguments: &[Type]| Type::Class("java.util.Map.Entry".to_string(), arguments.to_vec());
            let held = match (found.method.name.as_str(), arguments.as_slice()) {
                ("keySet", [key, _]) => key.clone(),
                ("values", [_, value]) => value.clone(),
                ("entrySet", both @ [_, _]) => entry(both),
                ("iterator", [element]) => element.clone(),
                _ => return None,
            };
            return Some(Type::Class(found.method.returns.erased().name(), vec![held]));
        }
        if let Some(taken) = self.taken(node, &found) {
            return Some(taken);
        }
        if found.declaring == "java.util.Arrays" && found.method.name == "asList" {
            return Some(Type::class("java.util.Arrays.ArrayList"));
        }
        let info = index.get(&found.declaring)?;
        info.bounded_member(&found.method.name, Some(&found.method.parameters))
            .cloned()
            .or_else(|| Some(found.method.generic_returns.clone()))
    }

    /// The type a value has where a method of it is called: javac casts what a generic method or field gives.
    pub fn receiver_kind(&self, node: Node<'a>, held: Option<Type>) -> Option<Type> {
        let object = matches!(&held, Some(Type::Class(name, _)) if name == "java.lang.Object");
        if object && matches!(unwrap(node).kind(), "method_invocation" | "field_access") {
            return self.kind_of(unwrap(node)).map(|kind| kind.erased());
        }
        held
    }
}

/// A type without its type arguments, a type variable as it is.
fn plain(kind: &Type) -> Type {
    match kind {
        Type::Variable(_) => kind.clone(),
        other => other.erased(),
    }
}

/// The text of a type in a message: the outer class without a leading `java.lang.` and, when `own` names one, without that
/// package; type arguments in full.
pub fn text(walk: &Walk, kind: &Type, own: Option<&str>) -> String {
    match kind {
        Type::Array(element) => format!("{}[]", text(walk, &element.erased(), own)),
        Type::Class(name, arguments) => {
            let binary = names::binary(walk.context, name);
            let package = names::package_of(&binary);
            let near = own == Some(package) && !package.is_empty();
            let outer = if near {
                names::short(&binary)
            } else {
                binary.strip_prefix("java.lang.").unwrap_or(&binary)
            };
            format!("{outer}{}", listed(walk, arguments))
        }
        Type::Primitive(name) => name.to_string(),
        _ => "Object".to_string(),
    }
}

fn listed(walk: &Walk, arguments: &[Type]) -> String {
    if arguments.is_empty() {
        return String::new();
    }
    let all: Vec<String> = arguments.iter().map(|argument| inner(walk, argument)).collect();
    format!("<{}>", all.join(","))
}

fn inner(walk: &Walk, kind: &Type) -> String {
    match kind {
        Type::Class(name, arguments) => {
            format!("{}{}", names::binary(walk.context, name), listed(walk, arguments))
        }
        Type::Array(element) => format!("{}[]", inner(walk, element)),
        Type::Variable(name) => name.clone(),
        Type::Bounded(lower, bound) => {
            format!("? {} {}", if *lower { "super" } else { "extends" }, inner(walk, bound))
        }
        Type::Wildcard => "?".to_string(),
        other => other.name(),
    }
}

/// The arguments of a call without comments.
pub fn passed(call: Node<'_>) -> Vec<Node<'_>> {
    call.child_by_field_name("arguments")
        .map_or_default(named_children)
        .into_iter()
        .filter(|part| !part.kind().ends_with("comment"))
        .collect()
}
