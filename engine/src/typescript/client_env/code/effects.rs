//! `import './monitor'`: the module is there for what its statements do, so the browser runs them.
use super::live::Live;
use super::module::Module;
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, Expression, Statement};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::LogicalOperator;

/// `module.exports = ...` and `exports.a = ...` only offer something.
fn is_offer(expression: &Expression) -> bool {
    let Expression::AssignmentExpression(write) = expression.get_inner_expression() else {
        return false;
    };
    let AssignmentTarget::StaticMemberExpression(member) = &write.left else {
        return false;
    };
    matches!(member.object.get_inner_expression(), Expression::Identifier(object)
        if object.name == "exports" || object.name == "module" && member.property.name == "exports")
}

fn acts(statement: &Statement) -> bool {
    match statement {
        Statement::ExpressionStatement(plain) => !is_offer(&plain.expression),
        Statement::IfStatement(_)
        | Statement::BlockStatement(_)
        | Statement::TryStatement(_)
        | Statement::ForStatement(_)
        | Statement::ForOfStatement(_)
        | Statement::ForInStatement(_)
        | Statement::WhileStatement(_)
        | Statement::SwitchStatement(_) => true,
        _ => false,
    }
}

impl Live<'_, '_> {
    /// Values that are only declared count once a statement uses them.
    pub fn effects(&mut self) {
        let acting = self
            .module
            .parsed
            .program
            .body
            .iter()
            .filter(|statement| acts(statement));
        let spans: Vec<Span> = acting.map(oxc_span::GetSpan::span).collect();
        for span in spans {
            self.runs(span);
        }
    }
}

/// The code asks whether the value is there, here or around here, so it does without: `if (key) start(key)`.
pub fn is_optional(module: &Module, id: NodeId) -> bool {
    let own = module.span(id);
    let text = module.text(own);
    let holds = |outer: Span| outer.contains_inclusive(own);
    let asks = |test: Span| holds(test) || module.text(test).contains(text);
    module.semantic.nodes().ancestors(id).any(|above| match above.kind() {
        AstKind::IfStatement(branch) => asks(branch.test.span()),
        AstKind::ConditionalExpression(choice) => asks(choice.test.span()),
        AstKind::LogicalExpression(logical) => {
            holds(logical.left.span()) || logical.operator == LogicalOperator::And && asks(logical.left.span())
        }
        AstKind::SwitchStatement(switch) => holds(switch.discriminant.span()),
        _ => false,
    })
}
