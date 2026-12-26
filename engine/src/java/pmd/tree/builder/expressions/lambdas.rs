//! Lambdas.
use super::super::{Builder, Marks, count, flag, text};
use crate::engine::nodes::sitter::code_children;
use crate::java::fields::Fields;
use tree_sitter::Node;

impl<'t> Builder<'_, 't> {
    pub fn lambda(&mut self, parent: u32, node: Node<'t>) -> u32 {
        let id = self.at(parent, "LambdaExpression", node);
        let parameters = node.field("parameters");
        let arity = parameters.map_or(0, |parameters| self.lambda_parameters(id, parameters));
        let body = node.field("body");
        let has_block = body.is_some_and(|body| body.kind() == "block");
        if let Some(body) = body {
            if has_block {
                self.block(id, body);
            } else {
                self.expr(id, body);
            }
        }
        self.set(id, "Arity", count(arity));
        self.set(id, "BlockBody", flag(has_block));
        self.set(id, "ExpressionBody", flag(body.is_some() && !has_block));
        id
    }

    fn lambda_parameters(&mut self, parent: u32, node: Node<'t>) -> usize {
        let id = self.at(parent, "LambdaParameterList", node);
        let parameters = if node.kind() == "identifier" {
            vec![node]
        } else {
            code_children(node)
        };
        for parameter in &parameters {
            let entry = self.at(id, "LambdaParameter", *parameter);
            if parameter.kind() == "identifier" {
                self.modifier_list(entry, parameter.start_byte(), &[]);
                self.variable(entry, *parameter, None, Marks::local("package", false));
                self.set(entry, "Visibility", text("package"));
                self.set(entry, "Final", flag(false));
            } else {
                self.parameter_parts(entry, *parameter, "package");
            }
        }
        self.set_size(id);
        parameters.len()
    }
}
