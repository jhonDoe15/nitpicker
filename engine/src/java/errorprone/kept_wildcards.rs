//! The type of an expression with its wildcard type arguments kept, so that the capture javac applies to a receiver
//! can be seen. A receiver's `? extends B` argument becomes a captured variable, kept as the bounded wildcard itself so
//! that its bound can serve as a receiver again; an unbounded one becomes a variable written `?`. Generic methods over
//! wildcard types and conditionals are inferred as javac does (`kept_inference`); where that inference is not one the
//! engine models, the walk is unsure and the caller leaves the decision to Error Prone.
use super::Context;
use super::vars::{Named, named};
use crate::engine::source::{children, named_children, parent};
use crate::java::types::expr::Receiver;
use crate::java::types::model::Type;
use std::cell::Cell;
use tree_sitter::Node;

pub(super) const CAPTURED: &str = "?";

pub(super) fn is_captured(kind: &Type) -> bool {
    matches!(kind, Type::Wildcard | Type::Bounded(..)) || matches!(kind, Type::Variable(name) if name == CAPTURED)
}

pub(super) fn has_wildcard(kind: &Type) -> bool {
    match kind {
        Type::Class(_, given) => given.iter().any(|each| is_captured(each) || has_wildcard(each)),
        Type::Array(element) | Type::Bounded(_, element) => has_wildcard(element),
        Type::Wildcard => true,
        Type::Variable(name) => name == CAPTURED,
        _ => false,
    }
}

/// Capture conversion of a receiver's type: each unbounded wildcard argument becomes a captured variable.
pub(super) fn capture(kind: Type) -> Type {
    match kind {
        Type::Class(name, given) => {
            let captured = given.into_iter().map(|each| {
                if matches!(each, Type::Wildcard) {
                    Type::Variable(CAPTURED.to_string())
                } else {
                    each
                }
            });
            Type::Class(name, captured.collect())
        }
        other => other,
    }
}

fn own_type(context: &Context, owner: &str) -> Type {
    let index = context.resolver.index;
    let own = index
        .get(owner)
        .map(|info| {
            info.type_parameters
                .iter()
                .map(|(name, _)| Type::Variable(name.clone()))
                .collect()
        })
        .unwrap_or_default();
    Type::Class(owner.to_string(), own)
}

fn implicit(parameter: Node) -> bool {
    parameter.kind() == "identifier"
        && parent(parameter).is_some_and(|holder| matches!(holder.kind(), "lambda_expression" | "inferred_parameters"))
}

/// The members' view of a receiver, its own type arguments kept as given, type variables of classes around it too.
pub(super) fn member_map(
    context: &Context,
    receiver: &Type,
    declaring: &str,
) -> std::collections::HashMap<String, Type> {
    let index = context.resolver.index;
    let mut map = index.member_map(receiver, declaring);
    if let (Some(info), Some(arguments)) = (index.get(declaring), index.arguments_as(receiver, declaring)) {
        if arguments.len() == info.type_parameters.len() {
            for ((name, _), argument) in info.type_parameters.iter().zip(arguments) {
                if !matches!(argument, Type::Wildcard) {
                    map.insert(name.clone(), argument);
                }
            }
        }
    }
    map
}

pub(super) fn mentions(kind: &Type, name: &str) -> bool {
    match kind {
        Type::Variable(own) => own == name,
        Type::Class(_, given) => given.iter().any(|each| mentions(each, name)),
        Type::Array(element) | Type::Bounded(_, element) => mentions(element, name),
        _ => false,
    }
}

/// A wildcard inside a wildcard's bound: an inferred captured variable put where a bound is written, which the
/// kept types cannot stand for.
fn nested_capture(kind: &Type) -> bool {
    match kind {
        Type::Bounded(_, bound) => is_captured(bound) || nested_capture(bound),
        Type::Class(_, given) => given.iter().any(nested_capture),
        Type::Array(element) => nested_capture(element),
        _ => false,
    }
}

pub(super) struct Walk<'c, 't> {
    pub context: &'c Context<'t>,
    pub unsure: Cell<bool>,
}

impl<'t> Walk<'_, 't> {
    pub(super) fn new<'c>(context: &'c Context<'t>) -> Walk<'c, 't> {
        Walk {
            context,
            unsure: Cell::new(false),
        }
    }

    pub(super) fn doubt(&self) -> Option<Type> {
        self.unsure.set(true);
        None
    }

    /// The type a value of this type has as a receiver: a captured variable stands for its bound, a type variable in
    /// scope for its first bound with wildcards kept.
    fn upper(&self, at: Node, kind: Type) -> Option<Type> {
        self.upper_past(at, kind, &mut Vec::new())
    }

    /// `upper`, past the type variables whose bounds were already read: javac refuses bounds that go round, and here
    /// such a variable stands for `Object`.
    fn upper_past(&self, at: Node, kind: Type, replaced: &mut Vec<String>) -> Option<Type> {
        match kind {
            Type::Bounded(false, bound) => self.upper_past(at, *bound, replaced),
            Type::Bounded(true, _) => self.doubt(),
            Type::Variable(name) if name != CAPTURED => {
                if replaced.contains(&name) {
                    return Some(Type::class(crate::java::types::model::OBJECT));
                }
                replaced.push(name.clone());
                let Some(parameter) = crate::java::types::scope::type_parameter(self.context.file, at, &name) else {
                    return Some(Type::Variable(name));
                };
                let bound = children(parameter)
                    .into_iter()
                    .find(|child| child.kind() == "type_bound")
                    .and_then(|bound| bound.named_child(0));
                match bound {
                    Some(bound) => self.upper_past(at, self.context.resolver.wildcards().type_node(bound)?, replaced),
                    None => Some(Type::class(crate::java::types::model::OBJECT)),
                }
            }
            other => Some(other),
        }
    }

    fn receiver(&self, expression: Node) -> Option<Type> {
        let kept = self.kept(expression)?;
        self.upper(expression, kept).map(capture)
    }

    fn plain(&self, expression: Node) -> Option<Type> {
        let kind = self.context.resolver.wildcards().type_of(expression)?;
        if has_wildcard(&kind) { self.doubt() } else { Some(kind) }
    }

    pub(super) fn kept(&self, expression: Node) -> Option<Type> {
        match expression.kind() {
            "parenthesized_expression" => self.kept(expression.named_child(0)?),
            "array_access" => match self.kept(expression.child_by_field_name("array")?)? {
                Type::Array(element) => Some(*element),
                _ => None,
            },
            "cast_expression" => self
                .context
                .resolver
                .wildcards()
                .type_node(expression.child_by_field_name("type")?),
            "this" => self.context.resolver.symbolic().type_of(expression),
            "ternary_expression" => self.conditional(expression),
            "switch_expression" => self.doubt(),
            "identifier" => self.identifier(expression),
            "field_access" => self.field(expression),
            "method_invocation" => self.call(expression),
            _ => self.plain(expression),
        }
    }

    fn identifier(&self, name: Node) -> Option<Type> {
        let context = self.context;
        match named(context, name) {
            Some(Named::Variable(declarator))
                if parent(declarator).is_some_and(|declaration| declaration.kind() != "field_declaration") =>
            {
                let declaration = parent(declarator)?;
                let inferred = declaration
                    .child_by_field_name("type")
                    .is_some_and(|kind| context.resolver.inferred_local(context.text(kind)));
                match declarator.child_by_field_name("value") {
                    Some(value) if inferred => self.kept(value),
                    _ => context.resolver.wildcards().type_of(name),
                }
            }
            Some(Named::Other(parameter)) if implicit(parameter) => match self.lambda_parameter(parameter) {
                Some(kind) => Some(kind),
                None if self.unsure.get() => None,
                None => self.plain(name),
            },
            Some(Named::Other(_)) => context.resolver.wildcards().type_of(name),
            _ => {
                let index = context.resolver.index;
                let mut owner = crate::java::types::scope::enclosing_type(context.file, context.resolver.scope, name)?;
                loop {
                    if index.field(&owner, context.text(name)).is_some() {
                        return self.member_field(own_type(context, &owner), context.text(name));
                    }
                    owner = owner
                        .rsplit_once(['.', '$'])
                        .map(|(outer, _)| outer.to_string())
                        .filter(|outer| index.has(outer))?;
                }
            }
        }
    }

    fn member_field(&self, owner: Type, name: &str) -> Option<Type> {
        let index = self.context.resolver.index;
        let (declaring, field) = index.field(&owner.name(), name)?;
        let declared = declaring.bounded_member(name, None).unwrap_or(&field.generic);
        Some(declared.substitute(&member_map(self.context, &owner, &declaring.name)))
    }

    fn field(&self, access: Node) -> Option<Type> {
        let context = self.context;
        let object = access.child_by_field_name("object")?;
        let field = access.child_by_field_name("field")?;
        if field.kind() == "this" || context.text(field) == "this" {
            let Some(Receiver::Static(owner)) = context.resolver.receiver(object) else {
                return self.doubt();
            };
            return Some(own_type(context, &owner));
        }
        let owner = match context.resolver.receiver(object) {
            Some(Receiver::Static(owner)) => Type::class(&owner),
            Some(Receiver::Value(_)) => self.receiver(object)?,
            None => return self.doubt(),
        };
        match owner {
            Type::Class(..) => self.member_field(owner, context.text(field)),
            _ => self.plain(access),
        }
    }

    pub(super) fn receiver_of(&self, call: Node, is_static: bool, declaring: &str) -> Result<Option<Type>, ()> {
        Ok(match call.child_by_field_name("object") {
            _ if is_static => None,
            Some(object) if object.kind() == "super" => self.context.resolver.symbolic().type_of(object),
            Some(object) => Some(self.receiver(object).ok_or(())?),
            None => Some(own_type(self.context, declaring)),
        })
    }

    /// Whether a generic method's type arguments may come from a wildcard: its receiver or an argument has one, or an
    /// argument is a generic call whose own inference joins this one.
    fn wild_inference(&self, receiver: Option<&Type>, call: Node) -> bool {
        let arguments = call
            .child_by_field_name("arguments")
            .map(named_children)
            .unwrap_or_default();
        let plain = arguments
            .into_iter()
            .filter(|argument| !matches!(argument.kind(), "lambda_expression" | "method_reference"));
        receiver.is_some_and(has_wildcard)
            || plain.into_iter().any(|argument| {
                self.nested(argument).is_some()
                    || self
                        .kept(argument)
                        .as_ref()
                        .is_some_and(|kind| is_captured(kind) || has_wildcard(kind))
                    || self.unsure.get()
            })
    }

    fn call(&self, call: Node) -> Option<Type> {
        let context = self.context;
        let object = call.child_by_field_name("object");
        if let Some(object) = object.filter(|_| {
            call.child_by_field_name("name")
                .is_some_and(|name| context.text(name) == "clone")
        }) {
            if let Some(array @ Type::Array(_)) = self.kept(object) {
                return Some(array);
            }
        }
        let Some(resolved) = context.resolver.resolve_call(call) else {
            return self.plain(call);
        };
        let method = &resolved.method;
        let index = context.resolver.index;
        let declaring = index.get(&resolved.declaring)?;
        let declared = declaring
            .bounded_member(&method.name, Some(&method.parameters))
            .unwrap_or(&method.generic_returns)
            .clone();
        let receiver = self.receiver_of(call, method.is_static, &resolved.declaring).ok()?;
        if !method.type_parameters.is_empty() {
            if !has_wildcard(&declared) && !self.wild_inference(receiver.as_ref(), call) {
                return self.plain(call);
            }
            let solved = self.solve_call(call, &resolved, receiver.as_ref(), true)?;
            let map = receiver
                .as_ref()
                .map(|receiver| member_map(context, receiver, &resolved.declaring))
                .unwrap_or_default();
            let fresh: std::collections::HashMap<String, Type> = method
                .type_parameters
                .iter()
                .map(|name| (name.clone(), Type::Variable(format!("{name}#"))))
                .collect();
            let solved: std::collections::HashMap<String, Type> = solved
                .into_iter()
                .map(|(name, kind)| (format!("{name}#"), kind))
                .collect();
            let result = declared.substitute(&fresh).substitute(&map).substitute(&solved);
            return if method
                .type_parameters
                .iter()
                .any(|name| mentions(&result, &format!("{name}#")))
                || nested_capture(&result)
            {
                self.doubt()
            } else {
                Some(result)
            };
        }
        Some(match receiver {
            Some(receiver) => declared.substitute(&member_map(context, &receiver, &resolved.declaring)),
            None => declared,
        })
    }

    /// The type of an implicitly typed lambda parameter, read from the function type the call around it expects;
    /// nothing when the call is not one the walk follows, or when it is unsure.
    pub(super) fn lambda_parameter(&self, parameter: Node) -> Option<Type> {
        let context = self.context;
        let lambda = std::iter::successors(Some(parameter), |each| parent(*each))
            .find(|each| each.kind() == "lambda_expression")?;
        let list = lambda.child_by_field_name("parameters")?;
        let at = if list.kind() == "identifier" {
            0
        } else {
            named_children(list)
                .iter()
                .position(|part| part.id() == parameter.id())?
        };
        let call = parent(lambda)
            .filter(|holder| holder.kind() == "argument_list")
            .and_then(parent)
            .filter(|holder| holder.kind() == "method_invocation")?;
        let position = named_children(call.child_by_field_name("arguments")?)
            .iter()
            .position(|part| part.id() == lambda.id())?;
        let Some(resolved) = context.resolver.resolve_call(call) else {
            let object = call.child_by_field_name("object")?;
            return if self.kept(object).as_ref().is_none_or(has_wildcard) {
                self.doubt()
            } else {
                None
            };
        };
        let method = &resolved.method;
        let index = context.resolver.index;
        let receiver = self.receiver_of(call, method.is_static, &resolved.declaring).ok()?;
        let map = receiver
            .as_ref()
            .map(|receiver| member_map(context, receiver, &resolved.declaring))
            .unwrap_or_default();
        let formal = method.generic_parameters.get(position)?.substitute(&map);
        let (functional, function) = index.functional_method(&formal.name())?;
        let taken = function
            .generic_parameters
            .get(at)?
            .substitute(&member_map(context, &formal, &functional.name));
        if method.type_parameters.iter().any(|name| mentions(&taken, name)) {
            if !self.wild_inference(receiver.as_ref(), call) {
                return None;
            }
            let solved = self.solve_call(call, &resolved, receiver.as_ref(), false)?;
            let taken = taken.substitute(&solved);
            return if method.type_parameters.iter().any(|name| mentions(&taken, name)) || nested_capture(&taken) {
                self.doubt()
            } else {
                Some(taken)
            };
        }
        Some(taken)
    }
}
