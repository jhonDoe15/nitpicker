//! Whether one field of a schema accepts a missing value.
use super::super::eval::Eval;
use oxc_ast::ast::{Argument, Expression};

/// Types that do not accept a missing value.
const REQUIRED: [&str; 8] = ["string", "url", "email", "uuid", "number", "boolean", "enum", "literal"];
const LENIENT: [&str; 6] = ["optional", "default", "nullish", "catch", "prefault", "exactOptional"];

impl<'m, 'b> Eval<'m, 'b> {
    pub fn is_zod(&self, expression: &Expression) -> bool {
        let Expression::Identifier(identifier) = expression.get_inner_expression() else {
            return false;
        };
        let imported = self
            .module
            .symbol(identifier)
            .and_then(|symbol| self.module.imported(symbol));
        imported.is_some_and(|(source, _)| source == "zod" || source.starts_with("zod/"))
    }

    /// `z.string().url()` and the like, which fail on a missing value.
    pub fn is_required(&self, schema: &'b Expression<'b>) -> bool {
        let call = match schema.get_inner_expression() {
            Expression::CallExpression(call) => call,
            Expression::Identifier(identifier) => {
                return self
                    .module
                    .initializer(identifier)
                    .is_some_and(|init| self.is_required(init));
            }
            _ => return false,
        };
        let Expression::StaticMemberExpression(part) = call.callee.get_inner_expression() else {
            return false;
        };
        let first = || call.arguments.first().and_then(Argument::as_expression);
        match part.property.name.as_str() {
            "literal" if self.is_zod(&part.object) => {
                first().is_some_and(|value| matches!(value.get_inner_expression(), Expression::StringLiteral(_)))
            }
            name if self.is_zod(&part.object) => REQUIRED.contains(&name),
            "or" => self.is_required(&part.object) && first().is_some_and(|other| self.is_required(other)),
            name => !LENIENT.contains(&name) && self.is_required(&part.object),
        }
    }
}
