//! Capture conversion over the engine's types, shared by the checks that compare a type argument with what a
//! wildcard stands for (`CollectionIncompatibleType`, `IncompatibleArgumentType`). A wildcard becomes a fresh variable
//! bounded by the wildcard and by the bound of the type parameter it fills; the variables are kept here, in `captured`,
//! until the check is done, because the model's `Type::Variable` carries no bounds yet.
use super::Context;
use super::compat::qualified;
use super::junit_more::bounded;
use crate::java::types::expr::{Call, Receiver};
use crate::java::types::model::Bindings;
use crate::java::types::model::{OBJECT, Type};
use crate::java::types::scope::enclosing_type;
use tree_sitter::Node;

const MARK: &str = "\u{1}capture";

pub(super) fn marker(kind: &Type) -> Option<usize> {
    match kind {
        Type::Variable(name) => name.strip_prefix(MARK).and_then(|at| at.parse().ok()),
        _ => None,
    }
}

pub(super) struct Captures<'c, 't> {
    pub context: &'c Context<'t>,
    pub node: Node<'t>,
    /// Fresh variables from capture conversion: how each prints and its upper bound.
    pub captured: std::cell::RefCell<Vec<(Type, Type)>>,
}

impl<'t> Captures<'_, 't> {
    pub(super) fn fresh(&self, shown: Type, upper: Type) -> Type {
        let mut captured = self.captured.borrow_mut();
        captured.push((shown, upper));
        Type::Variable(format!("{MARK}{}", captured.len() - 1))
    }

    /// The bounds of a type variable in scope, or of a fresh variable.
    pub(super) fn variable_upper(&self, kind: &Type) -> Type {
        match marker(kind) {
            Some(at) => {
                let upper = self.captured.borrow()[at].1.clone();
                self.upper(&upper)
            }
            None => bounded(self.context, self.node, kind, 0),
        }
    }

    /// `getUpperBound`, with what TypeCompatibility then sees of the type arguments: a wildcard stands for the bound of
    /// its parameter, `? extends B` for `B`.
    pub(super) fn upper(&self, kind: &Type) -> Type {
        match kind {
            Type::Variable(_) => self.variable_upper(kind),
            Type::Bounded(false, bound) => self.upper(bound),
            Type::Bounded(true, _) | Type::Wildcard => Type::class(OBJECT),
            Type::Class(name, given) => Type::Class(
                name.clone(),
                given.iter().map(|argument| self.argument(argument)).collect(),
            ),
            Type::Array(element) => Type::Array(Box::new(self.argument(element))),
            other => other.clone(),
        }
    }

    pub(super) fn argument(&self, kind: &Type) -> Type {
        match kind {
            Type::Bounded(false, bound) => self.upper(bound),
            Type::Bounded(true, _) | Type::Wildcard => Type::Wildcard,
            other => self.upper(other),
        }
    }

    /// The erased class of a type, its bound for a variable.
    pub(super) fn class_of(&self, kind: &Type) -> Option<String> {
        match self.upper(kind) {
            Type::Class(name, _) => Some(name),
            _ => None,
        }
    }

    /// `Types.capture`: each wildcard argument becomes a fresh variable.
    pub(super) fn capture(&self, kind: &Type) -> Type {
        let Type::Class(name, given) = kind else {
            return kind.clone();
        };
        let Some(info) = self.context.resolver.index.get(name) else {
            return kind.clone();
        };
        if info.type_parameters.len() != given.len() {
            return kind.clone();
        }
        let arguments = given
            .iter()
            .zip(&info.type_parameters)
            .map(|(argument, (_, declared))| match argument {
                Type::Wildcard => self.fresh(Type::Wildcard, declared.clone()),
                Type::Bounded(true, _) => self.fresh(argument.clone(), declared.clone()),
                Type::Bounded(false, bound) => {
                    let upper = match (self.class_of(bound), self.class_of(declared)) {
                        (Some(written), Some(own))
                            if own != OBJECT && !self.context.resolver.index.is_subtype(&written, &own) =>
                        {
                            let index = self.context.resolver.index;
                            let interface = |name: &str| index.get(name).is_some_and(|info| info.is_interface);
                            match () {
                                _ if index.is_subtype(&own, &written) => declared.clone(),
                                _ if interface(&written) && !interface(&own) => Type::class(&own),
                                _ if !interface(&written) => Type::class(&written),
                                _ => Type::class(&format!("{written}&{own}")),
                            }
                        }
                        _ => (**bound).clone(),
                    };
                    self.fresh(argument.clone(), upper)
                }
                other => other.clone(),
            })
            .collect();
        Type::Class(name.clone(), arguments)
    }

    /// `asSuper(capture(type), target)`'s type arguments; nothing for a raw type or a type that is not a subtype.
    pub(super) fn as_super(&self, kind: &Type, target: &str, depth: u8) -> Option<Vec<Type>> {
        let index = self.context.resolver.index;
        let kind = match kind {
            Type::Variable(_) if marker(kind).is_none() && depth < 8 => bounded(self.context, self.node, kind, 0),
            Type::Variable(_) if depth < 8 => {
                let upper = self.captured.borrow()[marker(kind)?].1.clone();
                return self.as_super(&upper, target, depth + 1);
            }
            other => other.clone(),
        };
        let Type::Class(name, given) = &kind else { return None };
        let info = index.get(name);
        let generic = info.is_some_and(|info| !info.type_parameters.is_empty());
        if generic && info.is_some_and(|info| info.type_parameters.len() != given.len()) {
            return None;
        }
        if name == target {
            return Some(given.clone());
        }
        if depth > 24 {
            return None;
        }
        let map: Bindings = info?
            .type_parameters
            .iter()
            .map(|(parameter, _)| parameter.clone())
            .zip(given.iter().cloned())
            .collect();
        let info = info?;
        let supers = if info.bounded_supers.is_empty() {
            &info.generic_supers
        } else {
            &info.bounded_supers
        };
        supers
            .iter()
            .find_map(|ancestor| self.as_super(&ancestor.substitute(&map), target, depth + 1))
    }

    /// `extractTypeArgAsMemberOfSupertype`.
    pub(super) fn type_argument(&self, kind: &Type, target: &str, at: usize) -> Option<Type> {
        self.as_super(&self.capture(kind), target, 0)?.into_iter().nth(at)
    }

    /// A class with its own type parameters, each a fresh variable printed by its name and bounded by its bound.
    pub(super) fn own_type(&self, class: &str) -> Type {
        let parameters = self
            .context
            .resolver
            .index
            .get(class)
            .map(|info| info.type_parameters.clone())
            .unwrap_or_default();
        Type::Class(
            class.to_string(),
            parameters
                .into_iter()
                .map(|(name, bound)| self.fresh(Type::Variable(name), bound))
                .collect(),
        )
    }

    /// `Signatures.prettyType`: simple names, a fresh variable as its wildcard.
    pub(super) fn pretty(&self, kind: &Type) -> String {
        if let Some(at) = marker(kind) {
            let shown = self.captured.borrow()[at].0.clone();
            return self.pretty(&shown);
        }
        match kind {
            Type::Class(name, given) => {
                let simple = name.rsplit('.').next().unwrap_or(name);
                if given.is_empty() {
                    simple.to_string()
                } else {
                    format!(
                        "{simple}<{}>",
                        given
                            .iter()
                            .map(|part| self.pretty(part))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            }
            Type::Array(element) => format!("{}[]", self.pretty(element)),
            Type::Wildcard => "?".to_string(),
            Type::Bounded(lower, bound) => {
                format!("? {} {}", if *lower { "super" } else { "extends" }, self.pretty(bound))
            }
            other => other.name(),
        }
    }

    pub(super) fn shown(&self, kind: &Type) -> String {
        if let Some(at) = marker(kind) {
            let shown = self.captured.borrow()[at].0.clone();
            return self.shown(&shown);
        }
        match kind {
            Type::Bounded(lower, bound) => {
                format!("? {} {}", if *lower { "super" } else { "extends" }, self.shown(bound))
            }
            Type::Class(name, given) if !given.is_empty() => format!(
                "{name}<{}>",
                given.iter().map(|part| self.shown(part)).collect::<Vec<_>>().join(",")
            ),
            other => qualified(other),
        }
    }

    /// Whether every class in the type is on the class path; javac would not get this far otherwise.
    pub(super) fn known(&self, kind: &Type) -> bool {
        match kind {
            Type::Class(name, arguments) => {
                name.split('&')
                    .all(|part| self.context.resolver.index.get(part).is_some())
                    && arguments.iter().all(|argument| self.known(argument))
            }
            Type::Array(element) | Type::Bounded(_, element) => self.known(element),
            _ => true,
        }
    }

    /// The type of the receiver of a call, as `getReceiverType` gives it: the type of the value written, the class for a
    /// static call, the class's own parameters for `this` and an unqualified call, the generic superclass for `super`.
    pub(super) fn call_receiver(&self, resolved: &Call) -> Option<Type> {
        let resolver = self.context.resolver;
        Some(match self.node.child_by_field_name("object") {
            Some(object) if object.kind() == "this" => {
                self.own_type(&enclosing_type(self.context.file, resolver.scope, self.node)?)
            }
            Some(object) if object.kind() == "super" => {
                let own = enclosing_type(self.context.file, resolver.scope, self.node)?;
                let info = resolver.index.get(&own)?;
                info.generic_supers
                    .iter()
                    .find(|ancestor| Some(ancestor.name()) == info.superclass)
                    .cloned()
                    .unwrap_or_else(|| Type::class(OBJECT))
            }
            Some(object) => match resolver.printing().receiver(object)? {
                Receiver::Value(kind) => kind,
                Receiver::Static(owner) => Type::class(&owner),
            },
            None => self.own_type(&resolved.declaring),
        })
    }
}
