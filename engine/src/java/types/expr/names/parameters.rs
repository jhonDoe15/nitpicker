//! The parameters of methods, constructors, records and lambdas.
use crate::engine::source::{children, named_children};
use crate::java::fields::Fields;
use crate::java::types::expr::Binding;
use crate::java::types::model::Type;
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

impl<'a> Resolver<'a> {
    pub(super) fn parameter(&self, declaration: Node, name: &str) -> Option<Binding<'a>> {
        let parameters = declaration.field("parameters")?;
        let is_name = |node: Node| node.kind() == "identifier" && self.file.text_of(node) == name;
        if is_name(parameters) {
            return Some(Binding::Local(self.lambda_parameter(declaration, 0)));
        }
        let mut position = 0;
        for parameter in children(parameters) {
            if is_name(parameter) || parameter_name(parameter).is_some_and(is_name) {
                return Some(Binding::Local(self.parameter_type(declaration, parameter, position)));
            }
            position += usize::from(parameter.is_named() && !parameter.kind().ends_with("comment"));
        }
        None
    }

    fn parameter_type(&self, declaration: Node, parameter: Node, position: usize) -> Option<Type> {
        match parameter.kind() {
            "spread_parameter" => {
                let element = named_children(parameter)
                    .into_iter()
                    .find_map(|part| self.type_node(part))?;
                Some(Type::Array(Box::new(element)))
            }
            "formal_parameter"
                if parameter
                    .field("type")
                    .is_none_or(|kind| self.file.text_of(kind) != "var") =>
            {
                self.declared_type(parameter, None)
            }
            _ => self.lambda_parameter(declaration, position),
        }
    }
}

fn parameter_name(parameter: Node<'_>) -> Option<Node<'_>> {
    match parameter.kind() {
        "formal_parameter" => parameter.field("name"),
        "spread_parameter" => children(parameter)
            .into_iter()
            .find(|part| part.kind() == "variable_declarator")?
            .field("name"),
        _ => None,
    }
}
