//! The method javac picks for a method reference: overload resolution with the parameter types of the function it
//! implements, and for `Type::name` both searches, the static one with every parameter and the one on an instance
//! that takes the first parameter as the receiver.
use super::Context;
use crate::java::types::expr::Call;
use crate::java::types::model::{ClassInfo, Method, Type};
use tree_sitter::Node;

/// The parameter types of the function a method reference implements, from its target type.
pub fn taken(context: &Context, reference: Node) -> Option<Vec<Type>> {
    let index = context.resolver.index;
    let target = context.resolver.type_of(reference)?;
    let (functional, function) = index.functional_method(&target.name())?;
    let map = index.member_map(&target, &functional.name);
    Some(
        function
            .generic_parameters
            .iter()
            .map(|kind| kind.substitute(&map))
            .collect(),
    )
}

/// javac's choice for the reference when it implements a function taking `taken`; nothing when it cannot be told.
pub fn chosen(context: &Context, reference: Node, taken: &[Type]) -> Option<Call> {
    let resolver = context.resolver;
    let index = resolver.index;
    let (owner, value) = resolver.reference_owner(reference)?;
    let last = *crate::engine::source::children(reference).last()?;
    let constructor = last.kind() == "new";
    if matches!(owner, Type::Array(_) | Type::Primitive(_)) {
        return None;
    }
    let methods: Vec<(&ClassInfo, &Method)> = if constructor {
        let info = index.get(&owner.name())?;
        info.methods
            .iter()
            .filter(|method| method.name == "<init>")
            .map(|method| (info, method))
            .collect()
    } else {
        index.methods(&owner.name(), context.text(last))
    };
    if methods.is_empty() {
        return None;
    }
    let through_super = crate::engine::source::children(reference)
        .first()
        .is_some_and(|first| first.kind() == "super" || context.text(*first).ends_with(".super"));
    let seen = |on: &Type| -> Vec<(&ClassInfo, &Method)> {
        methods
            .iter()
            .copied()
            .filter(|(class, method)| constructor || through_super || accessible(context, reference, class, method, on))
            .collect()
    };
    if value || constructor {
        return resolver.select_typed(owner.clone(), &seen(&owner), taken);
    }
    let first = resolver
        .select_typed(owner.clone(), &seen(&owner), taken)
        .filter(|call| call.method.is_static);
    let second = match taken.split_first() {
        Some((receiver, rest)) if receiver.open() || resolver.assignable(receiver, &owner, false) => {
            let on = if matches!(receiver, Type::Class(..)) && index.is_subtype(&receiver.name(), &owner.name()) {
                receiver.clone()
            } else {
                owner.clone()
            };
            resolver
                .select_typed(on.clone(), &seen(&on), rest)
                .filter(|call| !call.method.is_static)
        }
        _ => None,
    };
    match (first, second) {
        (Some(call), None) | (None, Some(call)) => Some(call),
        _ => None,
    }
}

/// Whether a protected method of a class in another package can be named here: from a subclass, and for an instance
/// method only on a value of that subclass.
fn accessible(context: &Context, at: Node, class: &ClassInfo, method: &Method, on: &Type) -> bool {
    if method.detail.access & 4 == 0 || class.package == context.resolver.scope.package {
        return true;
    }
    let index = context.resolver.index;
    let mut around = crate::java::types::scope::enclosing_type(context.file, context.resolver.scope, at);
    while let Some(own) = around {
        if index.is_subtype(&own, &class.name) {
            return method.is_static || index.is_subtype(&on.name(), &own);
        }
        around = own
            .rsplit_once(['.', '$'])
            .map(|(outer, _)| outer.to_string())
            .filter(|outer| index.has(outer));
    }
    false
}
