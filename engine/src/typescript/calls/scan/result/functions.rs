//! Whether a returned value is a function, such as the cleanup of a `subscribe` that a caller may keep or drop
//! (#5844).
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, TSType, TSTypeName};
use oxc_semantic::Semantic;

/// A function written out, a name that always holds one, or a choice between functions.
pub(super) fn is_function(semantic: &Semantic, value: &Expression) -> bool {
    match value.get_inner_expression() {
        Expression::ConditionalExpression(it) => {
            is_function(semantic, &it.consequent) && is_function(semantic, &it.alternate)
        }
        Expression::Identifier(name) => {
            let scoping = semantic.scoping();
            let symbol = name
                .reference_id
                .get()
                .and_then(|reference| scoping.get_reference(reference).symbol_id());
            symbol.is_some_and(|symbol| {
                !scoping.symbol_is_mutated(symbol)
                    && match semantic.symbol_declaration(symbol).kind() {
                        AstKind::Function(_) => true,
                        AstKind::VariableDeclarator(it) => {
                            it.id.is_binding_identifier() && it.init.as_ref().is_some_and(written_out)
                        }
                        _ => false,
                    }
            })
        }
        _ => written_out(value),
    }
}

fn written_out(value: &Expression) -> bool {
    matches!(
        value.get_inner_expression(),
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
    )
}

/// A written function type, or a promise or a union of nothing but such types and empty values.
pub(super) fn is_function_type(kind: &TSType) -> bool {
    match kind {
        TSType::TSFunctionType(_) => true,
        TSType::TSParenthesizedType(it) => is_function_type(&it.type_annotation),
        TSType::TSUnionType(union) => {
            let empty = |one: &TSType| {
                matches!(
                    one,
                    TSType::TSVoidKeyword(_) | TSType::TSUndefinedKeyword(_) | TSType::TSNullKeyword(_)
                )
            };
            union.types.iter().any(is_function_type)
                && union.types.iter().all(|one| empty(one) || is_function_type(one))
        }
        TSType::TSTypeReference(reference) => {
            matches!(&reference.type_name, TSTypeName::IdentifierReference(name) if name.name == "Promise")
                && reference
                    .type_arguments
                    .as_ref()
                    .and_then(|list| list.params.first())
                    .is_some_and(is_function_type)
        }
        _ => false,
    }
}
