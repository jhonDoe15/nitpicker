use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, Expression, ForStatementLeft, TSType, TSTypeAnnotation, VariableDeclarator};
use oxc_semantic::{NodeId, Semantic};
use oxc_span::GetSpan;

fn has_name(text: &str) -> bool {
    text.contains('_') && text.bytes().any(|byte| byte.is_ascii_uppercase())
}

fn is_named(annotation: Option<&TSTypeAnnotation>) -> bool {
    annotation.is_some_and(|it| !matches!(it.type_annotation, TSType::TSStringKeyword(_) | TSType::TSAnyKeyword(_)))
}

fn is_spelled(source: &Expression) -> bool {
    !matches!(
        source.get_inner_expression(),
        Expression::CallExpression(_) | Expression::Identifier(_)
    )
}

fn is_from_spelled_list(semantic: &Semantic, parameter: NodeId) -> bool {
    let nodes = semantic.nodes();
    let is_arrow = |id: &NodeId| matches!(nodes.kind(*id), AstKind::ArrowFunctionExpression(_));
    let function = nodes.ancestor_ids(parameter).find(is_arrow);
    let Some(AstKind::CallExpression(call)) = function.map(|id| nodes.parent_kind(id)) else {
        return false;
    };
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return false;
    };
    match member.object.get_inner_expression() {
        Expression::ArrayExpression(_) => true,
        list @ Expression::Identifier(_) => is_written_out(semantic, list),
        _ => false,
    }
}

fn declarator(semantic: &Semantic, node: NodeId, declared: &VariableDeclarator) -> bool {
    if is_named(declared.type_annotation.as_deref()) {
        return true;
    }
    let nodes = semantic.nodes();
    let looped = match nodes.parent_kind(nodes.parent_id(node)) {
        AstKind::ForOfStatement(each) => matches!(&each.left, ForStatementLeft::VariableDeclaration(it)
            if it.span().contains_inclusive(declared.span))
        .then_some(&each.right),
        _ => None,
    };
    let from = looped.or(declared.init.as_ref());
    matches!(declared.id, BindingPattern::BindingIdentifier(_)) && from.is_some_and(is_spelled)
}

pub fn is_written_out(semantic: &Semantic, index: &Expression) -> bool {
    match index.get_inner_expression() {
        Expression::StringLiteral(_) | Expression::StaticMemberExpression(_) => true,
        Expression::TemplateLiteral(template) => template.quasis.iter().any(|part| has_name(&part.value.raw)),
        Expression::BinaryExpression(sum) => [&sum.left, &sum.right]
            .iter()
            .any(|side| matches!(side, Expression::StringLiteral(text) if text.value.as_str().is_some_and(has_name))),
        Expression::ConditionalExpression(choice) => {
            is_written_out(semantic, &choice.consequent) && is_written_out(semantic, &choice.alternate)
        }
        Expression::Identifier(id) => {
            let scoping = semantic.scoping();
            let symbol = id
                .reference_id
                .get()
                .and_then(|id| scoping.get_reference(id).symbol_id());
            symbol.is_some_and(|symbol| {
                let node = scoping.symbol_declaration(symbol);
                match semantic.nodes().kind(node) {
                    AstKind::VariableDeclarator(declared) => declarator(semantic, node, declared),
                    AstKind::FormalParameter(parameter) => match parameter.type_annotation.as_deref() {
                        None => is_from_spelled_list(semantic, node),
                        written => is_named(written),
                    },
                    _ => false,
                }
            })
        }
        _ => false,
    }
}
