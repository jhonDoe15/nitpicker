//! Lambdas and method references, which wait until the types they take are found (JLS 18.2.1, 18.5.2.2).
use super::bounds::{inference, proper};
use super::poly::{Inside, Problem};
use super::resolve::named;
use crate::engine::source::{ancestor, named_children, walk};
use crate::java::fields::Fields;
use crate::java::types::model::{Type, mentions};
use crate::java::types::scope::Resolver;
use std::rc::Rc;
use tree_sitter::Node;

pub struct Deferred<'a, 't> {
    pub expression: Node<'t>,
    pub target: Type,
    /// The resolver that knows the parameters of the lambdas around the expression.
    pub inside: Inside<'a>,
}

impl<'a> Resolver<'a> {
    /// Takes the waiting expressions one at a time, first one whose inputs no other one gives.
    pub(super) fn reduce_deferred<'t>(&self, problem: &mut Problem<'a, 't>) {
        while !problem.deferred.is_empty() && !problem.bounds.unsure {
            let outputs: Vec<Vec<usize>> = problem.deferred.iter().map(|one| self.sides(problem, one).1).collect();
            let free = (0..problem.deferred.len()).find(|&at| {
                let inputs = self.sides(problem, &problem.deferred[at]).0;
                let given = |name: &usize| {
                    outputs
                        .iter()
                        .enumerate()
                        .any(|(other, out)| other != at && out.contains(name))
                };
                !inputs.iter().any(given)
            });
            let one = problem.deferred.remove(free.unwrap_or(0));
            self.bound_by_reference(problem, &one);
            let inputs = self.sides(problem, &one).0;
            self.resolve_variables(&mut problem.bounds, &inputs);
            self.reduce_function(problem, one);
        }
    }

    /// An exact method reference bounds the types it takes by the parameters of its method (JLS 18.2.1). Any other
    /// one whose types nothing else bounds is not modelled.
    fn bound_by_reference<'t>(&self, problem: &mut Problem<'a, 't>, one: &Deferred<'a, 't>) {
        if one.expression.kind() != "method_reference" {
            return;
        }
        let reader = self.reader(one);
        let target = problem.bounds.applied(&one.target);
        let Some((taken, _)) = reader.function_type(&target) else {
            return;
        };
        if taken.iter().all(proper) {
            return;
        }
        match reader.reference_parameters(one.expression) {
            Some((declared, _)) if declared.len() == taken.len() && declared.iter().all(proper) => {
                for (wanted, declared) in taken.iter().zip(&declared) {
                    self.below(&mut problem.bounds, wanted, declared);
                }
            }
            _ => {
                let mut inputs = Vec::new();
                taken.iter().for_each(|kind| named(kind, &mut inputs));
                problem.bounds.unsure |= inputs.iter().any(|at| {
                    let variable = &problem.bounds.variables[*at];
                    variable.equal.is_empty() && variable.lower.is_empty()
                });
            }
        }
    }

    fn reader<'r, 't>(&'r self, one: &'r Deferred<'a, 't>) -> &'r Resolver<'a> {
        one.inside.as_deref().unwrap_or(self)
    }

    /// The variables an expression takes and those its result says something about.
    fn sides(&self, problem: &Problem, one: &Deferred) -> (Vec<usize>, Vec<usize>) {
        let (mut inputs, mut outputs) = (Vec::new(), Vec::new());
        let target = problem.bounds.applied(&one.target);
        if inference(&target).is_some() {
            named(&target, &mut inputs);
        } else if let Some((taken, returned)) = self.reader(one).function_type(&target) {
            let explicit = one.expression.kind() == "lambda_expression" && written(one.expression, self.reader(one));
            if !explicit {
                taken.iter().for_each(|kind| named(kind, &mut inputs));
            }
            named(&returned, &mut outputs);
        }
        (inputs, outputs)
    }

    fn reduce_function<'t>(&self, problem: &mut Problem<'a, 't>, one: Deferred<'a, 't>) {
        let target = problem.bounds.applied(&one.target);
        let Some((taken, returned)) = self.reader(&one).function_type(&target) else {
            problem.bounds.unsure = true;
            return;
        };
        if one.expression.kind() == "lambda_expression" {
            self.reduce_lambda(problem, &one, taken, &returned);
        } else {
            self.reduce_reference(problem, &one, &taken, &returned);
        }
    }

    fn reduce_lambda<'t>(
        &self,
        problem: &mut Problem<'a, 't>,
        one: &Deferred<'a, 't>,
        taken: Vec<Type>,
        returned: &Type,
    ) {
        let lambda = one.expression;
        let reader = self.reader(one);
        let inside = if written(lambda, reader) {
            let declared = lambda.field("parameters").map_or_default(named_children);
            for (wanted, parameter) in taken.iter().zip(declared) {
                match reader.declared_type(parameter, None) {
                    Some(declared) => self.same(&mut problem.bounds, wanted, &declared),
                    None => problem.bounds.unsure = true,
                }
            }
            one.inside.clone()
        } else {
            let taken: Vec<Type> = taken.iter().map(|kind| problem.bounds.applied(kind)).collect();
            if !taken.iter().all(proper) {
                problem.bounds.unsure = true;
                return;
            }
            problem.lambdas.push((lambda.id(), taken.clone()));
            Some(Rc::new(reader.assuming(lambda.id(), taken)))
        };
        if proper(returned) {
            return;
        }
        let Some(body) = lambda.field("body") else { return };
        if body.kind() != "block" {
            self.constrain(problem, &inside, body, returned);
            return;
        }
        let mut values = Vec::new();
        walk(body, |node| {
            if node.kind() == "return_statement"
                && ancestor(node, &["lambda_expression", "class_body"]).is_some_and(|scope| scope == lambda)
            {
                values.extend(node.named_child(0));
            }
        });
        for value in values {
            self.constrain(problem, &inside, value, returned);
        }
    }

    fn reduce_reference<'t>(
        &self,
        problem: &mut Problem<'a, 't>,
        one: &Deferred<'a, 't>,
        taken: &[Type],
        returned: &Type,
    ) {
        if proper(returned) {
            return;
        }
        let taken: Vec<Type> = taken.iter().map(|kind| problem.bounds.applied(kind)).collect();
        // A method that infers its own result from what it is given is not modelled.
        let generic = self
            .reader(one)
            .reference_method(one.expression, &taken)
            .is_some_and(|(_, _, method, _)| {
                method
                    .type_parameters
                    .iter()
                    .any(|name| mentions(&method.generic_returns, name))
            });
        if generic {
            problem.bounds.unsure = true;
            return;
        }
        let found = taken
            .iter()
            .all(proper)
            .then(|| self.reader(one).reference_result(one.expression, &taken))
            .flatten();
        match found {
            Some(Type::Class(name, given)) if given.is_empty() && self.index.generic(&name) => {
                // `ArrayList::new` infers like a diamond.
                let count = self.index.get(&name).map_or(0, |info| info.type_parameters.len());
                let fresh = (0..count).map(|_| problem.bounds.fresh()).collect();
                self.below(&mut problem.bounds, &Type::Class(name, fresh), returned);
            }
            Some(found) => self.below(&mut problem.bounds, &found, returned),
            None => problem.bounds.unsure = true,
        }
    }
}

/// Whether the parameters of a lambda are written with their types.
fn written(lambda: Node, resolver: &Resolver) -> bool {
    let parameters = lambda.field("parameters").map_or_default(named_children);
    parameters.first().is_some_and(|first| {
        first.kind() == "formal_parameter"
            && first
                .field("type")
                .is_some_and(|kind| resolver.file.text_of(kind) != "var")
    })
}
