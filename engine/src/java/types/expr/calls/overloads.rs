//! Overloads ruled out by type arguments: a `List<Text>` is no `Collection<String>`, whatever the classes say
//! (JLS 4.5.1, 4.10.2). A raw type converts unchecked, and an argument whose type the context decides, or the engine
//! does not know for certain, rules nothing out.
use super::super::{Call, Resolver, Shape, call_arguments, enclosing_types, mentions, unwrap};
use crate::java::fields::Fields;
use crate::java::types::model::{ClassInfo, Method, Type};
use tree_sitter::Node;

impl Resolver<'_> {
    /// The choice among `candidates` without those whose type arguments rule them out. When none of the others can
    /// take the arguments, all of them are looked at: the code compiles, so the engine read a type argument wrong.
    pub(in crate::java::types::expr) fn select(
        &self,
        owner: Type,
        candidates: &[(&ClassInfo, &Method)],
        shapes: &[Shape],
    ) -> Option<Call> {
        self.select_among(owner, &self.fitting(candidates, shapes), shapes)
    }

    pub(in crate::java::types::expr) fn fitting<'c>(
        &self,
        candidates: &[(&'c ClassInfo, &'c Method)],
        shapes: &[Shape],
    ) -> Vec<(&'c ClassInfo, &'c Method)> {
        let left: Vec<_> = candidates
            .iter()
            .filter(|(class, method)| !self.ruled_out(class, method, shapes))
            .copied()
            .collect();
        let takes = |(class, method): &(&ClassInfo, &Method)| {
            self.visible(class, method)
                && (0..3).any(|phase| self.applicable(method, &method.parameters, shapes, phase))
        };
        if left.len() == candidates.len() || left.iter().any(takes) {
            left
        } else {
            candidates.to_vec()
        }
    }

    /// The type of an argument for its shape: its type arguments are kept only where the expression has them whatever
    /// place it stands in.
    pub(in crate::java::types::expr) fn shaped(&self, argument: Node, kind: Type) -> Shape {
        let kept = !matches!(&kind, Type::Class(_, given) if !given.is_empty()) || self.fixes_type_arguments(argument);
        Shape::Typed(if kept { kind } else { without_arguments(kind) })
    }

    fn fixes_type_arguments(&self, argument: Node) -> bool {
        let argument = unwrap(argument);
        match argument.kind() {
            "identifier" | "field_access" | "cast_expression" | "this" | "array_access" => true,
            "object_creation_expression" => !crate::java::javac::classes::diamond(self.file, argument),
            "method_invocation" if call_arguments(argument).is_empty() => {
                self.resolve_call(argument).is_some_and(|call| {
                    !call.raw
                        && !call
                            .method
                            .type_parameters
                            .iter()
                            .any(|name| mentions(&call.method.generic_returns, name))
                })
            }
            "method_invocation" if argument.field("object").is_none() => self.own_call_fixes_result(argument),
            _ => false,
        }
    }

    /// Whether no method an unqualified call can mean leaves type arguments of its result to the place it stands in.
    fn own_call_fixes_result(&self, call: Node) -> bool {
        let Some(name) = call.field("name").map(|name| self.file.text_of(name)) else {
            return false;
        };
        let own = enclosing_types(self.scope, call);
        let meant = own
            .iter()
            .map(|owner| self.index.methods(owner, name))
            .find(|methods| !methods.is_empty());
        meant.is_some_and(|methods| {
            methods.iter().all(|(_, method)| {
                !method
                    .type_parameters
                    .iter()
                    .any(|name| mentions(&method.generic_returns, name))
            })
        })
    }

    fn ruled_out(&self, class: &ClassInfo, method: &Method, shapes: &[Shape]) -> bool {
        let formals = class
            .bounded_formals(&method.name, &method.parameters)
            .unwrap_or(&method.generic_parameters);
        let fixed = formals.len() - usize::from(method.varargs && !formals.is_empty());
        shapes
            .iter()
            .zip(&formals[..fixed])
            .any(|(shape, formal)| match (shape, formal) {
                (Shape::Typed(given), Type::Class(name, wanted)) if !wanted.is_empty() => {
                    self.arguments_clash(given, name, wanted)
                }
                _ => false,
            })
    }

    fn arguments_clash(&self, given: &Type, name: &str, wanted: &[Type]) -> bool {
        let Type::Class(own, arguments) = given else {
            return false;
        };
        // The index gives the bound of a type parameter for an argument it knows nothing of.
        let vague = own.contains('&')
            || arguments.contains(&Type::Wildcard)
            || (arguments.is_empty() && self.index.generic(own));
        if vague || !self.index.is_subtype(own, name) || self.index.seen_raw(given, name) {
            return false;
        }
        let seen = self.index.declared_arguments_as(given, name).unwrap_or_default();
        seen.len() == wanted.len()
            && wanted
                .iter()
                .zip(&seen)
                .any(|(wanted, seen)| self.excludes(wanted, seen))
    }

    /// Whether the type argument `wanted` of a parameter is sure not to contain the type argument `seen`.
    fn excludes(&self, wanted: &Type, seen: &Type) -> bool {
        let outside = |low: &Type, high: &Type| match (low, high) {
            (Type::Class(low, _), Type::Class(high, _)) => {
                self.certain(low) && self.certain(high) && self.index.complete(low) && !self.index.is_subtype(low, high)
            }
            _ => false,
        };
        match wanted {
            Type::Bounded(false, bound) => outside(seen, bound),
            Type::Bounded(true, bound) => outside(bound, seen),
            _ => self.differ(wanted, seen),
        }
    }

    fn differ(&self, wanted: &Type, seen: &Type) -> bool {
        match (wanted, seen) {
            (Type::Class(one, inner), Type::Class(other, parts)) => {
                let differing =
                    || inner.len() == parts.len() && inner.iter().zip(parts).any(|(a, b)| self.differ(a, b));
                self.certain(one) && self.certain(other) && (one != other || differing())
            }
            (Type::Array(one), Type::Array(other)) => self.differ(one, other),
            _ => false,
        }
    }

    fn certain(&self, name: &str) -> bool {
        !name.contains('&') && self.index.has(name)
    }
}

pub(in crate::java::types::expr) fn without_arguments(kind: Type) -> Type {
    match kind {
        Type::Class(name, _) => Type::Class(name, Vec::new()),
        other => other,
    }
}
