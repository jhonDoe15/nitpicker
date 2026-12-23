//! Whether a body branches on a parameter, so that a value every caller gives removes code (#5045).
use crate::typescript::calls::sites::Site;
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, LogicalOperator};
use oxc_semantic::NodeId;
use oxc_span::GetSpan;

fn branches(site: &Site, node: NodeId) -> bool {
    let (child, parent) = site.up(node);
    let span = site.kind(child).span();
    match site.kind(parent) {
        AstKind::IfStatement(it) => it.test.span() == span,
        AstKind::ConditionalExpression(it) => it.test.span() == span,
        AstKind::SwitchStatement(it) => it.discriminant.span() == span,
        AstKind::UnaryExpression(it) => it.operator.is_not(),
        AstKind::BinaryExpression(it) => it.operator.is_equality(),
        AstKind::LogicalExpression(it) => it.left.span() == span || it.operator == LogicalOperator::And,
        _ => false,
    }
}

pub(super) fn tested(site: &Site, pattern: &BindingPattern) -> bool {
    let BindingPattern::BindingIdentifier(id) = pattern else {
        return false;
    };
    let Some(symbol) = id.symbol_id.get() else { return false };
    let mut references = site.semantic.symbol_references(symbol);
    references.any(|reference| branches(site, reference.node_id()))
}
