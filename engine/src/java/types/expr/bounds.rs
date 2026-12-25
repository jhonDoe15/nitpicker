//! Members of a value typed by a type variable are looked up in the variable's bounds, with the type arguments the
//! bounds are written with. Only a resolver that keeps type variables keeps an argument that mentions one
//! (`Comparable<T>`); elsewhere it is a wildcard.
use super::Resolver;
use crate::engine::source::{children, named_children};
use crate::java::types::model::{OBJECT, Type};
use crate::java::types::scope::type_parameter;
use tree_sitter::Node;

/// How many `T extends U` steps are followed.
const CHAIN: usize = 8;

impl Resolver<'_> {
    /// The class to look the method or field `name` up in, when `object` has the type `owner`. Only a value of
    /// a type variable differs from `owner`: its erased bound has lost the bound's type arguments.
    pub(super) fn member_owner(&self, object: Node, owner: Type, name: &str, method: bool) -> Type {
        let erased = match &owner {
            Type::Variable(_) => true,
            Type::Class(class, arguments) => {
                class.contains('&')
                    || (arguments.iter().all(|argument| *argument == Type::Wildcard) && self.index.generic(class))
            }
            _ => false,
        };
        if !erased || !in_generic_code(object) {
            return owner;
        }
        let variable = match &owner {
            Type::Variable(name) => Some(name.clone()),
            _ if self.symbolic => self.variable_of(object),
            _ => self.symbolic().variable_of(object),
        };
        let Some(variable) = variable else { return owner };
        let mut bounds = Vec::new();
        if !self.bounds_of(object, &variable, 0, &mut bounds) {
            return owner;
        }
        let declaring: Vec<&Type> = bounds
            .iter()
            .filter(|bound| self.declares(&bound.name(), name, method))
            .collect();
        // A bound that extends every other one declaring the name has all of their members.
        let under = |low: &&&Type| {
            declaring
                .iter()
                .all(|other| self.index.is_subtype(&low.name(), &other.name()))
        };
        let lowest = declaring.iter().find(under);
        match lowest {
            Some(lowest) => (*lowest).clone(),
            None if matches!(owner, Type::Variable(_)) => match bounds.as_slice() {
                [] => Type::class(OBJECT),
                [only] => only.clone(),
                several => Type::class(&several.iter().map(Type::name).collect::<Vec<_>>().join("&")),
            },
            None => owner,
        }
    }

    fn declares(&self, class: &str, name: &str, method: bool) -> bool {
        if method {
            self.index
                .methods(class, name)
                .iter()
                .any(|(declaring, _)| declaring.name != OBJECT)
        } else {
            self.index.field(class, name).is_some()
        }
    }

    /// The type variable a value is declared with. A call is asked for its declared result, because its type is
    /// already erased.
    fn variable_of(&self, object: Node) -> Option<String> {
        let object = super::unwrap(object);
        let (kind, own) = if object.kind() == "method_invocation" {
            let call = self.resolve_call(object)?;
            (
                call.method
                    .generic_returns
                    .substitute(&self.call_map(&call, object, true)),
                call.method.type_parameters.clone(),
            )
        } else {
            (self.type_of(object)?, Vec::new())
        };
        match kind {
            Type::Variable(name) if !own.contains(&name) => Some(name),
            _ => None,
        }
    }

    /// Collects the bounds of the variable, and tells whether all of them could be read.
    pub(super) fn bounds_of(&self, usage: Node, variable: &str, depth: usize, found: &mut Vec<Type>) -> bool {
        let Some(parameter) = type_parameter(self.file, usage, variable).filter(|_| depth < CHAIN) else {
            return false;
        };
        let list = children(parameter)
            .into_iter()
            .find(|child| child.kind() == "type_bound");
        list.map(named_children)
            .unwrap_or_default()
            .into_iter()
            .all(|part| match self.generic_type_node(part) {
                Some(Type::Variable(next)) => self.bounds_of(parameter, &next, depth + 1, found),
                Some(Type::Class(name, arguments)) => {
                    let erases = !self.symbolic;
                    let kept = |argument: Type| {
                        if erases && argument.mentions_variable() {
                            Type::Wildcard
                        } else {
                            argument
                        }
                    };
                    found.push(Type::Class(name, arguments.into_iter().map(kept).collect()));
                    true
                }
                _ => false,
            })
    }
}

impl Resolver<'_> {
    /// The bounds a type variable in scope is written with, as they stand; nothing when it is not in scope or one of
    /// them is not known.
    pub fn written_bounds(&self, usage: Node, variable: &str) -> Option<Vec<Type>> {
        let list = children(type_parameter(self.file, usage, variable)?)
            .into_iter()
            .find(|child| child.kind() == "type_bound");
        list.map(named_children)
            .unwrap_or_default()
            .into_iter()
            .map(|part| self.generic_type_node(part))
            .collect()
    }
}

/// Whether a declaration around the node has type parameters: without one, no type variable is in scope there.
fn in_generic_code(node: Node) -> bool {
    std::iter::successors(Some(node), |at| crate::engine::source::parent(*at))
        .any(|at| at.child_by_field_name("type_parameters").is_some())
}
