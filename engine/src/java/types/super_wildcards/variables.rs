//! A written `? super V` whose lower bound is a type variable with a bound of its own. Error Prone reports a variable
//! only when `Object` alone bounds it; the site is still cleared only when the variable's bound is, or inherits, the
//! class bound B of the parameter it fills, so that no type put in the variable's place later is a proper supertype
//! of B.
use super::{Classes, Declared, Indexed, erasure};
use crate::engine::source::{SourceFile, children, named_children, parent};
use crate::java::types::model::Type;
use crate::java::types::scope::{Resolver, type_parameter};
use tree_sitter::Node;

/// Whether the wildcard sits in the bound of a method's type variable that the variable itself is the lower bound of
/// (`<T extends G<? super T>>`), which is safe as `super_wildcards::site_is_safe` explains for class files.
fn in_own_method_bound(wildcard: Node, variable: Node) -> bool {
    let of_method = parent(variable)
        .and_then(parent)
        .is_some_and(|holder| holder.kind() == "method_declaration");
    let mut current = parent(wildcard);
    while let Some(node) = current {
        if node.id() == variable.id() {
            return of_method;
        }
        current = parent(node);
    }
    false
}

/// The class of the one bound a type parameter writes; `None` for no bound, several, or another variable.
fn written_bound(resolver: &Resolver, file: &SourceFile, variable: Node) -> Option<String> {
    let bound = children(variable)
        .into_iter()
        .find(|part| part.kind() == "type_bound")?;
    let [only] = named_children(bound)[..] else {
        return None;
    };
    let head = only.named_child(0).filter(|_| only.kind() == "generic_type");
    let head = head.unwrap_or(only);
    if type_parameter(file, variable, file.text_of(head)).is_some() {
        return None;
    }
    match resolver.type_node(only)? {
        Type::Class(name, _) => Some(name),
        _ => None,
    }
}

/// The class bound of G's parameter at `position`, when it is one class without type arguments.
fn plain_bound(classes: &Indexed, generic: &str, position: usize) -> Option<String> {
    match classes.declared(generic) {
        Declared::Missing => None,
        Declared::Source => classes.source_bound(generic, position),
        Declared::ClassFile => {
            let parameters = classes.type_parameters(generic)?;
            match parameters.get(position)?.bounds.as_slice() {
                [only] if !only.contains('<') => erasure(only),
                _ => None,
            }
        }
    }
}

pub(super) fn variable_keeps_bound(
    resolver: &Resolver,
    classes: &Indexed,
    generic: &str,
    position: usize,
    wildcard: Node,
) -> bool {
    let file = resolver.file;
    let Some(lower) = named_children(wildcard)
        .into_iter()
        .rfind(|part| !part.kind().ends_with("comment"))
        .filter(|part| part.kind() == "type_identifier")
    else {
        return false;
    };
    let Some(variable) = type_parameter(file, wildcard, file.text_of(lower)) else {
        return false;
    };
    if classes.declared(generic) != Declared::Missing && in_own_method_bound(wildcard, variable) {
        return true;
    }
    let Some(bound) = plain_bound(classes, generic, position) else {
        return false;
    };
    written_bound(resolver, file, variable).is_some_and(|own| own == bound || classes.inherits(&own, &bound))
}
