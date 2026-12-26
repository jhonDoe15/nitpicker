//! What lambdas and method references say about the type variables of the call they are an argument of.
use super::{Inference, add_missing, is_object};
use crate::engine::source::{Up, children};
use crate::java::fields::Fields;
use crate::java::types::expr::FUNCTIONS;
use crate::java::types::model::{Bindings, Type, mentions};
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

impl Resolver<'_> {
    pub(super) fn infer_from_functions(&self, inference: &mut Inference) {
        let mut upper = Bindings::default();
        for (position, argument) in inference.arguments.clone().into_iter().enumerate() {
            let pattern = inference
                .formal(position)
                .filter(|_| FUNCTIONS.contains(&argument.kind()));
            let Some(pattern) = pattern else { continue };
            let Some((taken, returned)) = self.function_type(&pattern.substitute(&inference.outer)) else {
                inference.wait_for(pattern);
                continue;
            };
            if argument.kind() == "lambda_expression" {
                self.infer_from_parameters(inference, argument, &taken);
            } else {
                self.infer_from_reference(inference, argument, &taken, &mut upper);
            }
            self.infer_from_result(inference, argument, (&taken, &returned));
        }
        // A bound reference taking `Object` (`set::contains`) only bounds a variable by `Object`: other arguments
        // decide first.
        add_missing(&mut inference.inferred, upper);
    }

    /// Reads the written parameter types of a lambda.
    fn infer_from_parameters(&self, inference: &mut Inference, lambda: Node, taken: &[Type]) {
        let written = lambda.field("parameters").map_or_default(children);
        let written = written.into_iter().filter(|part| part.kind() == "formal_parameter");
        for (wanted, parameter) in taken.iter().zip(written) {
            let is_typed = parameter
                .field("type")
                .is_some_and(|kind| self.file.text_of(kind) != "var");
            let declared = is_typed.then(|| self.declared_type(parameter, None)).flatten();
            if let Some(declared) = declared {
                let variables = &inference.method().type_parameters;
                self.unify(wanted, &declared, variables, &mut inference.inferred);
            }
        }
    }

    /// Reads the parameter types of the method a reference names. They only bound a variable from above: one that other
    /// arguments already fixed keeps that type (`L` is `SubListener<T>` for `run(new SubListener<T>(),
    /// listener::accept)`).
    fn infer_from_reference(&self, inference: &mut Inference, reference: Node, taken: &[Type], upper: &mut Bindings) {
        let (declared, unbound) = self.reference_parameters(reference).unwrap_or_default();
        let mut found = Bindings::default();
        for (wanted, declared) in taken.iter().zip(declared) {
            self.unify(wanted, &declared, &inference.method().type_parameters, &mut found);
        }
        let is_argument = inference
            .call
            .up()
            .is_some_and(|parent| parent.kind() == "argument_list");
        if unbound && is_argument {
            return;
        }
        for (name, kind) in found {
            let is_upper = !unbound && is_object(&kind);
            let into = if is_upper { &mut *upper } else { &mut inference.inferred };
            into.entry(name).or_insert(kind);
        }
    }

    fn infer_from_result(&self, inference: &mut Inference, argument: Node, (taken, returned): (&[Type], &Type)) {
        let variables = &inference.method().type_parameters;
        if !variables.iter().any(|name| mentions(returned, name)) {
            return;
        }
        let result = if !inference.functions || self.is_busy(argument) {
            None
        } else if argument.kind() == "lambda_expression" {
            self.busy.borrow_mut().insert(argument.id());
            let result = self.lambda_result(argument);
            self.busy.borrow_mut().remove(&argument.id());
            result
        } else {
            let taken: Vec<Type> = taken.iter().map(|kind| kind.substitute(&inference.inferred)).collect();
            self.reference_result(argument, &taken)
        };
        match result {
            Some(result) => self.unify(returned, &result, variables, &mut inference.inferred),
            None => inference.wait_for(returned),
        }
    }
}
