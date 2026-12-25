//! The types of a resolver that reads members as they are declared (`Resolver::linting`): fields, results and
//! parameters keep their bounded wildcards, and a value whose type is a type variable in scope keeps that variable.
//! `Bounded` or `Wildcard` at the top of a type stands for the variable javac captures the wildcard to.
use super::{Call, Resolver};
use crate::engine::source::{children, named_children, parent};
use crate::java::types::model::{ClassInfo, Field, Method, OBJECT, Type, flag};
use crate::java::types::scope::type_parameter;
use std::collections::HashMap;
use tree_sitter::Node;

/// The type a captured wildcard extends, through arrays; any other type as it is.
fn uncaptured(kind: Type) -> Type {
    match kind {
        Type::Bounded(false, bound) => uncaptured(*bound),
        Type::Bounded(true, _) | Type::Wildcard => Type::class(OBJECT),
        Type::Array(element) => Type::Array(Box::new(uncaptured(*element))),
        other => other,
    }
}

impl Resolver<'_> {
    /// What the type parameters of `declaring` stand for when a member is used through `receiver`. Where members are
    /// read as declared, the type arguments of the receiver stay as they are, with no bound in place of a variable of
    /// the class around it.
    pub(super) fn member_map(&self, receiver: &Type, declaring: &str) -> HashMap<String, Type> {
        if !self.as_declared {
            return self.index.member_map(receiver, declaring);
        }
        self.index.declared_map(&self.captured(receiver), declaring)
    }

    /// A receiver with each `?` among its type arguments as `? extends` the bound of its type parameter.
    pub fn captured(&self, receiver: &Type) -> Type {
        let Type::Class(name, given) = receiver else {
            return receiver.clone();
        };
        if !given.contains(&Type::Wildcard) {
            return receiver.clone();
        }
        let bounds = self.index.arguments_as(receiver, name).unwrap_or_default();
        let one = |(position, argument): (usize, &Type)| match argument {
            Type::Wildcard => Type::Bounded(
                false,
                Box::new(bounds.get(position).cloned().unwrap_or(Type::class(OBJECT))),
            ),
            other => other.clone(),
        };
        Type::Class(name.clone(), given.iter().enumerate().map(one).collect())
    }

    /// The type of a field read through `owner`: erased when that is a raw type.
    pub(super) fn field_as_declared(&self, owner: &Type, declaring: &ClassInfo, field: &Field) -> Type {
        if field.flags & flag::STATIC == 0 && self.raw_member(owner, declaring) {
            return field.kind.clone();
        }
        let written = declaring.bounded_member(&field.name, None).unwrap_or(&field.generic);
        written.substitute(&self.member_map(owner, &declaring.name))
    }

    fn raw_member(&self, owner: &Type, declaring: &ClassInfo) -> bool {
        self.raw(owner) || self.index.seen_raw(owner, &declaring.name)
    }

    /// A picked method with its bounded wildcards back in its signature.
    pub(super) fn signed_as_declared(&self, class: &ClassInfo, method: &Method) -> Method {
        let mut method = method.clone();
        if self.as_declared {
            if let Some(formals) = class.bounded_formals(&method.name, &method.parameters) {
                method.generic_parameters = formals.to_vec();
            }
            if let Some(returns) = class.bounded_member(&method.name, Some(&method.parameters)) {
                method.generic_returns = returns.clone();
            }
        }
        method
    }

    /// The result of a call whose method and type variables are known, as javac gives it: erased through a raw type.
    pub(super) fn result_as_declared(&self, call: Node, resolved: &Call) -> Option<Type> {
        let method = &resolved.method;
        if method.name == "getClass" && method.parameters.is_empty() {
            let of = self.bounded_erasure(call, &resolved.receiver);
            return Some(Type::Class(
                "java.lang.Class".to_string(),
                vec![Type::Bounded(false, Box::new(of))],
            ));
        }
        if resolved.raw && !method.is_static {
            return Some(method.returns.clone());
        }
        let kind = method.generic_returns.substitute(&self.call_map(resolved, call, true));
        if matches!(&kind, Type::Variable(name) if method.type_parameters.contains(name)) {
            return self
                .target(call, false)
                .filter(|target| !target.open())
                .map(Type::boxed);
        }
        if kind.open() && !self.in_scope(call, &kind) {
            return Some(method.returns.clone());
        }
        Some(kind)
    }

    fn bounded_erasure(&self, at: Node, kind: &Type) -> Type {
        match uncaptured(kind.clone()) {
            variable @ Type::Variable(_) => self.erased_bound(at, &variable).unwrap_or(Type::class(OBJECT)),
            other => other.erased(),
        }
    }

    /// Whether a type that is a type variable at the top can be used at a place: always where members are not read as
    /// declared and it is none, and where they are when the variable is in scope there.
    pub(super) fn usable(&self, at: Node, kind: &Type) -> bool {
        !kind.open() || (self.as_declared && self.in_scope(at, kind))
    }

    fn in_scope(&self, at: Node, kind: &Type) -> bool {
        match kind {
            Type::Variable(name) => type_parameter(self.file, at, name).is_some(),
            Type::Array(element) => self.in_scope(at, element),
            _ => true,
        }
    }

    /// A functional interface type whose function type javac reads: each wildcard among its type arguments gives its
    /// own bound (JLS 9.9).
    pub(super) fn function_target(&self, target: &Type) -> Type {
        let bound = |argument: &Type| match argument {
            Type::Bounded(_, bound) => (**bound).clone(),
            other => other.clone(),
        };
        match self.plain(target.clone()) {
            Type::Class(name, given) if self.as_declared => Type::Class(name, given.iter().map(bound).collect()),
            other => other,
        }
    }

    /// The type a value has where it is passed or used through: a captured variable gives its bound.
    pub(super) fn plain(&self, kind: Type) -> Type {
        if self.as_declared { uncaptured(kind) } else { kind }
    }

    /// The type of an argument as overload resolution compares it: a type variable gives its first bound.
    pub(super) fn passed(&self, at: Node, kind: Type) -> Type {
        match self.plain(kind) {
            variable @ Type::Variable(_) if self.as_declared => self.erased_bound(at, &variable).unwrap_or(variable),
            other => other,
        }
    }

    /// The type of a `var` that takes the elements of a type with a wildcard: the bound of the wildcard, where members
    /// are read as declared. Left out for a class that bounds its type parameters, where the bounds count too.
    pub(super) fn element_as_declared(&self, iterated: &Type) -> Option<Type> {
        let Type::Class(name, _) = iterated else { return None };
        let elements = if self.as_declared {
            self.index.declared_arguments_as(iterated, "java.lang.Iterable")?
        } else {
            return None;
        };
        let plain = self
            .index
            .get(name)?
            .type_parameters
            .iter()
            .all(|(_, bound)| *bound == Type::class(OBJECT));
        match elements.first()? {
            Type::Bounded(false, bound) if plain => Some((**bound).clone()),
            Type::Bounded(true, _) | Type::Wildcard if plain => Some(Type::class(OBJECT)),
            _ => None,
        }
    }

    /// Whether both branches of a `?:` have the type arguments of the type they share. Where members are read as
    /// declared, javac makes a type up for branches that differ in them, which the engine does not.
    pub(super) fn shared_as_declared(&self, one: &Type, other: &Type, shared: &Type) -> bool {
        let Type::Class(name, given) = shared else { return true };
        let holds = |branch: &Type| self.index.declared_arguments_as(branch, name).unwrap_or_default() == *given;
        !self.as_declared || (holds(one) && holds(other))
    }

    fn erased_bound(&self, at: Node, kind: &Type) -> Option<Type> {
        let Type::Variable(name) = kind else {
            return Some(kind.erased());
        };
        match self.upper_bounds(at, name)?.as_slice() {
            [] => Some(Type::class(OBJECT)),
            [only] => Some(only.erased()),
            _ => None,
        }
    }

    /// The bounds a type variable in scope is written with, through the variables it extends; nothing when one of
    /// them is not known.
    pub fn upper_bounds(&self, at: Node, name: &str) -> Option<Vec<Type>> {
        let mut found = Vec::new();
        self.bounds_of(at, name, 0, &mut found).then_some(found)
    }

    /// Whether each type variable in a type is declared once around a place, as far out as the variables of an outer
    /// declaration can be used: where two have one name, the type does not tell which of them it means.
    pub fn unambiguous(&self, at: Node, kind: &Type) -> bool {
        !kind.contains(&|part| matches!(part, Type::Variable(name) if self.declarations(at, name) != 1))
    }

    fn declarations(&self, at: Node, name: &str) -> usize {
        let mut count = 0;
        let mut current = Some(at);
        while let Some(node) = current {
            if node.kind().ends_with("_declaration") {
                let own = children(node)
                    .into_iter()
                    .find(|child| child.kind() == "type_parameters")
                    .map(named_children)
                    .unwrap_or_default();
                let names = own.iter().filter_map(|parameter| {
                    named_children(*parameter)
                        .into_iter()
                        .find(|part| part.kind() == "type_identifier")
                });
                count += names.filter(|written| self.file.text_of(*written) == name).count();
                let closed = matches!(
                    node.kind(),
                    "interface_declaration" | "enum_declaration" | "record_declaration" | "annotation_type_declaration"
                );
                if closed || crate::java::helpers::has_modifier(node, "static") {
                    break;
                }
            }
            current = parent(node);
        }
        count
    }
}
