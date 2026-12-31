//! Finding the declaration of a member in the file being checked.
use super::Context;
use crate::java::types::expr::{Binding, Receiver};
use crate::java::types::model::Type;
use tree_sitter::Node;

/// The field declaration and declarator of `name` in the class `declaring`, when the file declares it.
pub fn field_declarator<'t>(context: &Context<'t>, declaring: &str, name: &str) -> Option<(Node<'t>, Node<'t>)> {
    context
        .scopes()
        .fields_named(name)
        .iter()
        .copied()
        .find(|(declaration, _)| {
            let owner = crate::java::types::scope::enclosing_type(context.file, context.resolver.scope, *declaration);
            owner.as_deref() == Some(declaring)
        })
}

/// The field a name or field access stands for: its declaring class and the field.
pub fn field_of<'a>(
    context: &'a Context,
    expression: Node,
) -> Option<(
    &'a crate::java::types::model::ClassInfo,
    &'a crate::java::types::model::Field,
)> {
    match expression.kind() {
        "identifier" => match context.resolver.binding(expression, context.text(expression)) {
            Some(Binding::Field(_, declaring, field)) => Some((declaring, field)),
            _ => None,
        },
        "field_access" => {
            let (object, name) = (
                expression.child_by_field_name("object")?,
                expression.child_by_field_name("field")?,
            );
            let (Receiver::Value(Type::Class(owner, _)) | Receiver::Static(owner)) =
                context.resolver.receiver(object)?
            else {
                return None;
            };
            context.resolver.index.field(&owner, context.text(name))
        }
        _ => None,
    }
}
