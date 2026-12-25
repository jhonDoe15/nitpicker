//! What a call passes for something that the called function reads from its parameters.
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use crate::typescript::outlived_timeout::world::names::Value;
use oxc_ast::AstKind;

impl<'w> World<'w> {
    /// The argument behind `inner`, an expression of `function` that reads a parameter.
    pub fn passed(&self, inner: At<'w>, call: At<'w>, function: At<'w>) -> Option<At<'w>> {
        let Value::Parameter { parameter, path } = self.value(inner) else {
            return None;
        };
        self.argument_for(parameter, &path, call, function)
    }

    pub fn argument_for(&self, parameter: At<'w>, path: &[String], call: At<'w>, function: At<'w>) -> Option<At<'w>> {
        let index = function.parameters().iter().position(|one| *one == parameter)?;
        let argument = call.argument(index).or_else(|| match parameter.kind() {
            AstKind::FormalParameter(it) => it.initializer.as_ref().map(|value| parameter.to(&**value).bare()),
            _ => None,
        })?;
        path.iter()
            .try_fold(argument, |at, name| self.property(self.object(at)?, name))
    }
}
