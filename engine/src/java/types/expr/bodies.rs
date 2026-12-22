//! What the body of a lambda gives, where javac checks it while choosing an overload: the lambda takes no parameters
//! or writes their types, and the returned expression has a type of its own (JLS 15.12.2.2, 15.2).
use super::mentions;
use super::{Binding, Resolver};
use crate::engine::source::{children, named_children};
use crate::java::types::model::Type;
use tree_sitter::Node;

impl Resolver<'_> {
    /// The types the lambda is known to return. A result left out is not held against any overload.
    pub(super) fn lambda_returns(&self, lambda: Node) -> Vec<Type> {
        let explicit = lambda.child_by_field_name("parameters").is_some_and(|list| {
            list.kind() == "formal_parameters"
                && named_children(list).into_iter().all(|part| {
                    part.child_by_field_name("type").is_none_or(|written| self.file.text_of(written) != "var")
                })
        });
        let Some(body) = lambda.child_by_field_name("body").filter(|_| explicit) else { return Vec::new() };
        let mut returned = Vec::new();
        if body.kind() == "block" {
            returned_expressions(body, &mut returned);
        } else {
            returned.push(body);
        }
        if returned.is_empty() || !self.claim(lambda) {
            return Vec::new();
        }
        let found = returned.into_iter().filter_map(|expression| self.standalone(expression)).collect();
        self.busy.borrow_mut().remove(&lambda.id());
        found
    }

    /// Whether a function returning `wanted` takes a returned `result`. A primitive result converts to more JDK
    /// types than `assignable` knows (a constant narrows before it boxes), so only a class outside the JDK rules it out.
    pub(super) fn takes(&self, wanted: &Type, result: &Type) -> bool {
        match (result, wanted) {
            (Type::Primitive(_), Type::Class(name, _)) => name.starts_with("java."),
            (Type::Primitive(_), _) => false,
            _ => self.assignable(result, wanted, false),
        }
    }

    fn standalone(&self, expression: Node) -> Option<Type> {
        let expression = super::unwrap(expression);
        let own_type = match expression.kind() {
            "string_literal" | "binary_expression" | "cast_expression" | "field_access" | "identifier" | "this"
            | "class_literal" | "array_access" | "array_creation_expression" | "instanceof_expression"
            | "unary_expression" | "character_literal" | "true" | "false" => true,
            number if number.ends_with("_literal") && number != "null_literal" => true,
            "object_creation_expression" => {
                let written = expression.child_by_field_name("type")?;
                !self.file.text_of(written).trim_end().ends_with("<>")
            }
            "method_invocation" => {
                let call = self.resolve_call(expression)?;
                !call.method.type_parameters.iter().any(|name| mentions(&call.method.generic_returns, name))
            }
            _ => false,
        };
        if !own_type || self.reads_shadowed_field(expression) {
            return None;
        }
        let kind = self.type_of(expression)?;
        let known = matches!(kind, Type::Class(..) | Type::Array(_) | Type::Primitive(_));
        (known && kind != Type::Primitive("void")).then_some(kind)
    }

    /// A pattern binding named like a field: the name is typed as the field, so nothing can be concluded from it.
    fn reads_shadowed_field(&self, node: Node) -> bool {
        if node.kind() == "identifier" {
            let name = self.file.text_of(node);
            return matches!(self.binding(node, name), Some(Binding::Field(..))) && self.pattern_variable(node, name).is_some();
        }
        children(node).into_iter().any(|child| self.reads_shadowed_field(child))
    }
}

/// The expressions of the `return`s that belong to this body, not to a lambda or class inside it.
fn returned_expressions<'t>(node: Node<'t>, found: &mut Vec<Node<'t>>) {
    for child in children(node) {
        match child.kind() {
            "lambda_expression" | "class_body" | "interface_body" | "enum_body" | "annotation_type_body" => {}
            "return_statement" => found.extend(named_children(child).into_iter().find(|part| !part.kind().ends_with("comment"))),
            _ => returned_expressions(child, found),
        }
    }
}
