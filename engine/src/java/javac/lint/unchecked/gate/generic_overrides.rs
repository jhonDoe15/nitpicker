//! A method with no type parameters of its own that overrides a generic one.
use super::super::super::Lint;
use crate::java::types::model::{Method, Type};

/// Whether a supertype declares a generic method that a method of the class with this name and arity may override.
/// Every supertype is asked: the index's lookup leaves out a declaration that a nearer one overrides.
pub fn declares(lint: &Lint, owner: &str, name: &str, arity: usize) -> bool {
    let fits = |method: &&Method| method.name == name && method.parameters.len() == arity;
    let Some(class) = lint.index.get(owner) else {
        return true;
    };
    let own: Vec<&Method> = class.methods.iter().filter(fits).collect();
    let mut waiting: Vec<&str> = class
        .superclass
        .iter()
        .chain(&class.interfaces)
        .map(String::as_str)
        .collect();
    let mut seen = vec![owner];
    while let Some(parent) = waiting.pop() {
        if seen.contains(&parent) {
            continue;
        }
        seen.push(parent);
        let Some(info) = lint.index.get(parent) else {
            return true;
        };
        let inherited = |method: &&Method| !method.is_private && !(info.is_interface && method.is_static);
        let overridden = info.methods.iter().filter(fits).filter(inherited).any(|method| {
            !method.type_parameters.is_empty() && (own.is_empty() || own.iter().any(|own| may_override(own, method)))
        });
        if overridden {
            return true;
        }
        waiting.extend(info.superclass.iter().chain(&info.interfaces).map(String::as_str));
    }
    false
}

fn bare_variable(kind: &Type) -> bool {
    match kind {
        Type::Array(element) => bare_variable(element),
        other => matches!(other, Type::Variable(_)),
    }
}

/// Whether two methods of one name and arity can have the same parameters: they cannot where the inherited one writes
/// a parameter that is no type variable and whose erasure differs.
fn may_override(own: &Method, inherited: &Method) -> bool {
    let written = inherited.generic_parameters.iter().zip(&inherited.parameters);
    written
        .zip(&own.parameters)
        .all(|((written, erased), own)| bare_variable(written) || erased == own)
}
