//! What the browser gets in place of a variable that is missing there.
use super::super::module::Module;
use super::leaves;
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, Expression, Statement};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::{LogicalOperator, UnaryOperator};

const PUBLIC_SIGNS: [&str; 3] = ["_PUBLIC_", "VITE_", "REACT_APP_"];
const BROWSER_NAMES: [&str; 2] = ["window", "location"];
const LOCAL_ADDRESSES: [&str; 4] = ["localhost", "127.0.0.1", "0.0.0.0", "[::1]"];

fn within(outer: Span, inner: Span) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

fn is_sign(name: &str) -> bool {
    BROWSER_NAMES.contains(&name) || PUBLIC_SIGNS.iter().any(|sign| name.contains(sign))
}

/// The code names a public variable or a browser value.
fn signed(module: &Module, part: Span) -> bool {
    module.within(part).any(|(_, kind)| match kind {
        AstKind::IdentifierReference(identifier) => is_sign(&identifier.name),
        AstKind::IdentifierName(name) => is_sign(&name.name),
        AstKind::StringLiteral(literal) => {
            literal.value.as_str().is_some_and(|value| PUBLIC_SIGNS.iter().any(|sign| value.starts_with(sign)))
        }
        _ => false,
    })
}

/// The code around `inner` in `whole` reads a public variable or a browser value, itself or through a constant.
fn offers(module: &Module, whole: Span, inner: Span) -> bool {
    let around = [Span::new(whole.start, inner.start), Span::new(inner.end, whole.end)];
    around.into_iter().any(|part| {
        signed(module, part)
            || module.within(part).any(|(_, kind)| match kind {
                AstKind::IdentifierReference(identifier) => {
                    module.initializer(identifier).is_some_and(|init| signed(module, init.span()))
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

fn starts_text<'x>(expression: &'x Expression) -> Option<&'x str> {
    match expression.get_inner_expression() {
        Expression::StringLiteral(literal) => literal.value.as_str(),
        Expression::TemplateLiteral(template) => template.quasis.first().map(|quasi| quasi.value.raw.as_str()),
        _ => None,
    }
}

/// A value that serves every user: not empty, and not an address of the user's own machine.
fn is_real(module: &Module, expression: &Expression) -> bool {
    if is_empty(expression) {
        return false;
    }
    let value = match expression.get_inner_expression() {
        Expression::Identifier(identifier) => module.initializer(identifier).unwrap_or(expression),
        other => other,
    };
    let text = module.text(value.span());
    let written = matches!(value.get_inner_expression(), Expression::StringLiteral(_) | Expression::TemplateLiteral(_));
    !(written && LOCAL_ADDRESSES.iter().any(|address| text.contains(address)))
}

/// A path such as `'/api'` asks the site that the page came from.
fn is_path(expression: &Expression) -> bool {
    starts_text(expression).is_some_and(|text| text.starts_with('/') && !text.starts_with("//"))
}

/// Some other value is used where the read at `span` is missing, and `accepts` it.
fn replaced_by(module: &Module, span: Span, accepts: &dyn Fn(&Expression) -> bool) -> bool {
    module.semantic.nodes().iter().any(|node| match node.kind() {
        AstKind::LogicalExpression(logical) => {
            logical.operator != LogicalOperator::And && within(logical.left.span(), span) && accepts(&logical.right)
        }
        AstKind::ConditionalExpression(choice) => {
            within(choice.span, span) && !within(choice.alternate.span(), span) && accepts(&choice.alternate)
        }
        AstKind::AssignmentPattern(with_default) => within(with_default.span, span) && accepts(&with_default.right),
        AstKind::BindingProperty(property) => {
            property.span == span
                && matches!(&property.value, BindingPattern::AssignmentPattern(with_default)
                    if accepts(&with_default.right))
        }
        _ => false,
    })
}

fn stands_in(module: &Module, span: Span) -> bool {
    replaced_by(module, span, &|other| is_real(module, other))
}

/// The browser asks its own site instead.
pub fn has_own_path(module: &Module, span: Span) -> bool {
    replaced_by(module, span, &is_path)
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
