//! What the browser gets in place of a variable that is missing there.
use super::guards::leaves;
use super::module::Module;
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, Expression, Statement};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::{LogicalOperator, UnaryOperator};

const BROWSER_SIGNS: [&str; 4] = ["_PUBLIC_", "VITE_", "window", "location"];

fn within(outer: Span, inner: Span) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

/// The code around `inner` in `whole` reads a public variable or a browser value, itself or through a constant.
fn offers(module: &Module, whole: Span, inner: Span) -> bool {
    let text = module.parsed.text;
    let signed = |span: Span| {
        let part = &text[span.start as usize..span.end as usize];
        BROWSER_SIGNS.iter().any(|sign| part.contains(sign))
    };
    let around = [Span::new(whole.start, inner.start), Span::new(inner.end, whole.end)];
    around.into_iter().any(|part| {
        signed(part)
            || module.within(part).any(|(_, kind)| match kind {
                AstKind::IdentifierReference(identifier) => {
                    module.initializer(identifier).is_some_and(|init| signed(init.span()))
                }
                _ => false,
            })
    })
}

/// The other operands and branches around a read: a public variable or a browser value there is what the browser gets.
pub fn has_browser_choice(module: &Module, id: NodeId) -> bool {
    let nodes = module.semantic.nodes();
    let own = nodes.kind(id).span();
    let mut inner = own;
    let mut denied = false;
    for above in nodes.ancestors(id) {
        let whole = match above.kind() {
            AstKind::LogicalExpression(logical) if logical.operator != LogicalOperator::And || denied => logical.span,
            AstKind::ConditionalExpression(choice) if !within(choice.test.span(), own) => choice.span,
            AstKind::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => {
                denied = true;
                inner = unary.span;
                continue;
            }
            AstKind::LogicalExpression(_)
            | AstKind::ConditionalExpression(_)
            | AstKind::ParenthesizedExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSAsExpression(_)
            | AstKind::TemplateLiteral(_)
            | AstKind::ChainExpression(_) => {
                inner = above.kind().span();
                continue;
            }
            _ => return false,
        };
        if offers(module, whole, inner) {
            return true;
        }
        inner = whole;
    }
    false
}

fn is_empty(expression: &Expression) -> bool {
    match expression.get_inner_expression() {
        Expression::StringLiteral(literal) => literal.value.as_str().is_some_and(str::is_empty),
        Expression::Identifier(identifier) => identifier.name == "undefined",
        Expression::NullLiteral(_) => true,
        _ => false,
    }
}

/// The variable that a read is stored in.
fn holder(module: &Module, span: Span) -> Option<SymbolId> {
    module.semantic.nodes().iter().find_map(|node| match node.kind() {
        AstKind::VariableDeclarator(declarator) => {
            let same = declarator.init.as_ref().is_some_and(|init| init.get_inner_expression().span() == span);
            declarator.id.get_binding_identifier().filter(|_| same)?.symbol_id.get()
        }
        _ => None,
    })
}

/// The read only starts off a variable that is set again later, as in `let url = process.env.URL; if (...) url = '/'`.
pub fn is_replaced(module: &Module, span: Span) -> bool {
    holder(module, span).is_some_and(|symbol| module.semantic.scoping().symbol_is_mutated(symbol))
}

/// Another value stands in where the variable is missing, so code that a server also runs works in both places.
pub fn has_stand_in(module: &Module, span: Span) -> bool {
    let nodes = module.semantic.nodes();
    let held = holder(module, span).is_some_and(|symbol| {
        let mut uses = module.semantic.scoping().get_resolved_references(symbol);
        uses.any(|each| stands_in(module, nodes.kind(each.node_id()).span()))
    });
    held || stands_in(module, span) || has_answered(module, span)
}

fn stands_in(module: &Module, span: Span) -> bool {
    module.semantic.nodes().iter().any(|node| match node.kind() {
        AstKind::LogicalExpression(logical) => {
            logical.operator != LogicalOperator::And && within(logical.left.span(), span) && !is_empty(&logical.right)
        }
        AstKind::ConditionalExpression(choice) => {
            within(choice.span, span) && !within(choice.alternate.span(), span) && !is_empty(&choice.alternate)
        }
        AstKind::AssignmentPattern(with_default) => within(with_default.span, span) && !is_empty(&with_default.right),
        AstKind::BindingProperty(property) => {
            property.span == span
                && matches!(&property.value, BindingPattern::AssignmentPattern(with_default)
                    if !is_empty(&with_default.right))
        }
        _ => false,
    })
}

/// An earlier `if (process.env.NEXT_PUBLIC_URL) return ...` of the same block has the value meant for the browser.
fn has_answered(module: &Module, span: Span) -> bool {
    let answered = |statements: &[Statement]| {
        statements.iter().take_while(|statement| statement.span().end <= span.start).any(|statement| match statement {
            Statement::IfStatement(branch) => {
                let test = branch.test.span();
                leaves(&branch.consequent) && offers(module, test, Span::new(test.end, test.end))
            }
            _ => false,
        })
    };
    module.semantic.nodes().iter().any(|node| match node.kind() {
        AstKind::FunctionBody(body) if within(body.span, span) => answered(&body.statements),
        AstKind::BlockStatement(block) if within(block.span, span) => answered(&block.body),
        _ => false,
    })
}
