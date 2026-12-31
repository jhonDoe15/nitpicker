//! Expressions whose type their place decides: generic calls, diamonds, conditionals, lambdas and method references.
use super::bounds::{Bounds, inference};
use super::functions::Deferred;
use crate::java::fields::Fields;
use crate::java::javac::classes::diamond;
use crate::java::types::expr::{Call, unwrap};
use crate::java::types::expr::{call_arguments, switch_values};
use crate::java::types::model::{Bindings, OBJECT, Type, mentions};
use crate::java::types::scope::Resolver;
use std::rc::Rc;
use tree_sitter::Node;

/// The resolver an expression is read with: the one inside a lambda, or the one that started.
pub type Inside<'a> = Option<Rc<Resolver<'a>>>;

/// What one run of inference works on.
#[derive(Default)]
pub struct Problem<'a, 't> {
    pub bounds: Bounds,
    pub deferred: Vec<Deferred<'a, 't>>,
    /// Each generic call met, with its result as it stands before the variables are found.
    pub calls: Vec<(usize, Type)>,
    pub lambdas: Vec<(usize, Vec<Type>)>,
}

impl<'a> Resolver<'a> {
    /// The generic call an expression is, when its place can decide its type.
    pub(super) fn generic_call(&self, expression: Node) -> Option<Call> {
        let resolved = match expression.kind() {
            "method_invocation" => self.resolve_call(expression)?,
            "object_creation_expression" if diamond(self.file, expression) => self.resolve_constructor(expression)?,
            _ => return None,
        };
        let method = &resolved.method;
        let created = expression.kind() == "object_creation_expression";
        let written = expression.field("type_arguments").is_some() && !created;
        let decided = created
            || method
                .type_parameters
                .iter()
                .any(|name| mentions(&method.generic_returns, name));
        (decided && !written && !resolved.raw && !method.type_parameters.is_empty()).then_some(resolved)
    }

    /// `⟨expression → target⟩`
    pub(super) fn constrain<'t>(
        &self,
        problem: &mut Problem<'a, 't>,
        inside: &Inside<'a>,
        expression: Node<'t>,
        target: &Type,
    ) {
        let expression = unwrap(expression);
        let reader = inside.as_deref().unwrap_or(self);
        match expression.kind() {
            "lambda_expression" | "method_reference" => problem.deferred.push(Deferred {
                expression,
                target: target.clone(),
                inside: inside.clone(),
            }),
            "ternary_expression" if !matches!(target, Type::Primitive(_)) => {
                for branch in ["consequence", "alternative"] {
                    if let Some(branch) = expression.field(branch) {
                        self.constrain(problem, inside, branch, target);
                    }
                }
            }
            "switch_expression" if !matches!(target, Type::Primitive(_)) => {
                for value in switch_values(expression) {
                    self.constrain(problem, inside, value, target);
                }
            }
            _ => match reader.generic_call(expression) {
                Some(call) => {
                    if let Some(made) = self.invoke(problem, inside, expression, &call)
                        && !matches!(target, Type::Primitive(_))
                    {
                        self.below(&mut problem.bounds, &made, target);
                    }
                }
                None => match reader.type_of(expression) {
                    Some(found) => self.below(&mut problem.bounds, &found, target),
                    None => problem.bounds.unsure = true,
                },
            },
        }
    }

    /// The variables and constraints of a generic call; the type it gives in terms of them.
    pub(super) fn invoke<'t>(
        &self,
        problem: &mut Problem<'a, 't>,
        inside: &Inside<'a>,
        node: Node<'t>,
        resolved: &Call,
    ) -> Option<Type> {
        let method = &resolved.method;
        let reader = inside.as_deref().unwrap_or(self);
        let mut map: Bindings = reader.member_map(&resolved.receiver, &resolved.declaring);
        map.retain(|name, _| !method.type_parameters.contains(name));
        // A captured wildcard as a type argument is one type of its own, not the wildcard it came from.
        problem.bounds.unsure |= method
            .generic_parameters
            .iter()
            .any(|formal| captured_argument(formal, &map));
        let variables: Vec<Type> = method.type_parameters.iter().map(|_| problem.bounds.fresh()).collect();
        for (name, variable) in method.type_parameters.iter().zip(&variables) {
            map.insert(name.clone(), variable.clone());
        }
        // Bounds between variables are lost in the index; a diamond also infers those of its class.
        problem.bounds.unsure |= method.detail.linked_bounds
            || (method.name == "<init>" && {
                let info = self.index.get(&resolved.declaring)?;
                info.source_bounds.iter().any(Option::is_none)
                    || info.written_bounds.iter().any(Type::mentions_variable)
            });
        for (bound, variable) in method.type_bounds.iter().zip(&variables) {
            let Type::Class(name, _) = bound else { continue };
            if name == OBJECT {
                continue;
            }
            if self.index.generic(name) {
                let declared = self.index.declared(name);
                self.below(&mut problem.bounds, variable, &declared);
                if let Some(at) = inference(variable) {
                    problem.bounds.variables[at].vague = Some(name.clone());
                }
            } else {
                self.below(&mut problem.bounds, variable, bound);
            }
        }
        let made = if method.name == "<init>" {
            let info = self.index.get(&resolved.declaring)?;
            let own = info.type_parameters.iter();
            let given = own
                .map(|(name, _)| Type::Variable(name.clone()).substitute(&map))
                .collect();
            Type::Class(info.name.clone(), given)
        } else {
            method.generic_returns.substitute(&map)
        };
        let arguments = call_arguments(node);
        let formals: Vec<Type> = method
            .generic_parameters
            .iter()
            .map(|kind| kind.substitute(&map))
            .collect();
        let last = formals.len().saturating_sub(1);
        let spread = method.varargs
            && (arguments.len() != formals.len()
                || arguments
                    .last()
                    .is_some_and(|argument| !matches!(reader.type_of(*argument), Some(Type::Array(_) | Type::Null))));
        let unchecked = problem.bounds.unchecked;
        for (position, argument) in arguments.into_iter().enumerate() {
            let formal = match formals.get(position.min(last)) {
                Some(Type::Array(element)) if spread && position >= last => element,
                Some(formal) => formal,
                None => {
                    problem.bounds.unsure = true;
                    return None;
                }
            };
            self.constrain(problem, inside, argument, formal);
        }
        let made = if problem.bounds.unchecked > unchecked && method.name != "<init>" {
            method.returns.clone()
        } else {
            made
        };
        problem.calls.push((node.id(), made.clone()));
        Some(made)
    }
}

/// Whether a parameter names a class with, directly, a type argument that stands for a captured wildcard.
fn captured_argument(formal: &Type, map: &Bindings) -> bool {
    match formal {
        Type::Class(_, given) => given.iter().any(|argument| match argument {
            Type::Variable(name) => map.get(name).is_some_and(Type::is_wildcard),
            other => captured_argument(other, map),
        }),
        Type::Array(element) | Type::Bounded(_, element) => captured_argument(element, map),
        _ => false,
    }
}
