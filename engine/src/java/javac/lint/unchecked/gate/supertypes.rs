//! What the supertypes of a class declare that a method of it may override.
use super::super::super::Lint;
use crate::java::types::model::{Method, Type};

/// Whether a supertype declares a generic method that a method of the class with this name and arity may override.
pub fn declares_generic(lint: &Lint, owner: &str, name: &str, arity: usize) -> bool {
    let mine = |method: &&Method| method.name == name && method.parameters.len() == arity;
    let class = lint.index.get(owner);
    let own: Vec<&Method> = class.map_or_default(|class| class.methods.iter().filter(mine).collect());
    declares(lint, owner, name, arity, |method| {
        !method.type_parameters.is_empty() && (own.is_empty() || own.iter().any(|own| may_override(own, method)))
    })
}

/// Whether a supertype declares a method of this name and arity that a class inherits and `wanted` takes. Every
/// supertype is asked: the index's lookup leaves out a declaration that a nearer one overrides. A supertype the engine
/// does not know counts.
pub fn declares(lint: &Lint, owner: &str, name: &str, arity: usize, wanted: impl Fn(&Method) -> bool) -> bool {
    let Some(class) = lint.index.get(owner) else {
        return true;
    };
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
        let inherited = |method: &&Method| {
            let hidden = method.is_private || (info.is_interface && method.is_static);
            method.name == name && method.parameters.len() == arity && !hidden
        };
        if info.methods.iter().filter(inherited).any(&wanted) {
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
