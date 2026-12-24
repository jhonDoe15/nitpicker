//! Code that only runs on the server: the branches of a test such as `typeof window === 'undefined'`.
use super::module::{Module, literal};
pub mod fallbacks;
mod skipped;

pub use skipped::is_server_only;

use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, BinaryExpression, ChainElement, Expression, Statement, StaticMemberExpression};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UnaryOperator};

const BROWSER_GLOBALS: [&str; 5] = ["window", "document", "navigator", "self", "localStorage"];
const MAX_ALIASES: usize = 3;

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Browser,
    Server,
}

impl Side {
    fn other(self) -> Side {
        if self == Side::Browser { Side::Server } else { Side::Browser }
    }
}

fn named_side(name: &str) -> Option<Side> {
    let plain = name.to_ascii_lowercase().replace('_', "");
    match plain.trim_start_matches("is").trim_start_matches("on").trim_start_matches("in").trim_start_matches("running")
    {
        "server" | "serverside" | "ssr" | "node" => Some(Side::Server),
        "browser" | "client" | "clientside" | "canusedom" | "hasdom" | "dom" | "hydrated" => Some(Side::Browser),
        _ => None,
    }
}

fn is_undefined(expression: &Expression) -> bool {
    match expression.get_inner_expression() {
        Expression::StringLiteral(literal) => literal.value.as_str() == Some("undefined"),
        Expression::Identifier(identifier) => identifier.name == "undefined",
        _ => false,
    }
}

/// `typeof window`, `window` or `globalThis.window`.
fn is_browser_global(expression: &Expression) -> bool {
    match expression.get_inner_expression() {
        Expression::Identifier(identifier) => BROWSER_GLOBALS.contains(&identifier.name.as_str()),
        Expression::StaticMemberExpression(member) => {
            member.property.name == "window" || is_browser_global(&member.object)
        }
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::StaticMemberExpression(member) => {
                member.property.name == "window" || is_browser_global(&member.object)
            }
            _ => false,
        },
        Expression::UnaryExpression(unary) => {
            unary.operator == UnaryOperator::Typeof && is_browser_global(&unary.argument)
        }
        _ => false,
    }
}

/// `typeof process`, which only a server has.
fn is_process_type(expression: &Expression) -> bool {
    matches!(expression.get_inner_expression(), Expression::UnaryExpression(unary)
        if unary.operator == UnaryOperator::Typeof
            && matches!(unary.argument.get_inner_expression(), Expression::Identifier(name) if name.name == "process"))
}

/// What a comparison with the other operand says: a missing global or `false` turns the test round, and a value that
/// only the server has names it.
fn compared_side(module: &Module, one: &Expression, other: &Expression, aliases: usize) -> Option<Side> {
    let value = literal(other);
    if is_process_type(one) {
        return Some(if is_undefined(other) { Side::Browser } else { Side::Server });
    }
    if let Some(value) = value.as_deref().filter(|_| !is_browser_global(one)) {
        let Expression::StaticMemberExpression(member) = one.get_inner_expression() else {
            return None;
        };
        return match member.property.name.as_str() {
            "NEXT_RUNTIME" => Some(Side::Server),
            "NODE_ENV" if value == "test" => Some(Side::Server),
            _ => None,
        };
    }
    if is_browser_global(one) {
        return if is_undefined(other) { Some(Side::Server) } else { Some(Side::Browser) };
    }
    match other.get_inner_expression() {
        Expression::BooleanLiteral(truth) => {
            side(module, one, aliases).map(|found| if truth.value { found } else { found.other() })
        }
        _ => None,
    }
}

/// Where the code runs when the test holds.
fn side(module: &Module, test: &Expression, aliases: usize) -> Option<Side> {
    if is_browser_global(test) {
        return Some(Side::Browser);
    }
    match test.get_inner_expression() {
        Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => {
            side(module, &unary.argument, aliases).map(Side::other)
        }
        Expression::BinaryExpression(binary) => {
            let compared = || {
                compared_side(module, &binary.left, &binary.right, aliases)
                    .or_else(|| compared_side(module, &binary.right, &binary.left, aliases))
            };
            match binary.operator {
                BinaryOperator::Equality | BinaryOperator::StrictEquality => compared(),
                BinaryOperator::Inequality | BinaryOperator::StrictInequality => {
                    compared().filter(|_| !is_partial(binary)).map(Side::other)
                }
                BinaryOperator::In => match &binary.left {
                    Expression::StringLiteral(name) if name.value.as_str() == Some("window") => Some(Side::Browser),
                    _ => None,
                },
                _ => None,
            }
        }
        Expression::LogicalExpression(logical) if logical.operator == LogicalOperator::And => {
            side(module, &logical.left, aliases).or_else(|| side(module, &logical.right, aliases))
        }
        Expression::CallExpression(call) => match call.callee.get_inner_expression() {
            Expression::Identifier(callee) => named_side(callee.name.as_str()),
            _ => None,
        },
        Expression::Identifier(identifier) => {
            let init = (aliases < MAX_ALIASES).then(|| module.initializer(identifier)).flatten();
            let request = matches!(identifier.name.as_str(), "req" | "request").then_some(Side::Server);
            init.and_then(|init| side(module, init, aliases + 1))
                .or_else(|| named_side(identifier.name.as_str()))
                .or(request)
        }
        Expression::StaticMemberExpression(member) => member_side(member),
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::StaticMemberExpression(member) => member_side(member),
            _ => None,
        },
        Expression::ConditionalExpression(choice) if is_nothing(&choice.alternate) => {
            side(module, &choice.test, aliases)
        }
        _ => None,
    }
}

fn is_nothing(expression: &Expression) -> bool {
    is_undefined(expression)
        || matches!(expression.get_inner_expression(), Expression::NullLiteral(_))
        || matches!(expression.get_inner_expression(), Expression::BooleanLiteral(truth) if !truth.value)
}

fn member_side(member: &StaticMemberExpression) -> Option<Side> {
    match member.property.name.as_str() {
        "NEXT_RUNTIME" => Some(Side::Server),
        name => named_side(name),
    }
}

/// `NODE_ENV !== 'test'` and `NEXT_RUNTIME !== 'edge'` say nothing about the browser.
fn is_partial(binary: &BinaryExpression) -> bool {
    [&binary.left, &binary.right].into_iter().any(|one| {
        matches!(one.get_inner_expression(), Expression::StaticMemberExpression(member)
            if matches!(member.property.name.as_str(), "NODE_ENV" | "NEXT_RUNTIME"))
    })
}

fn within(outer: Span, inner: Span) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

pub fn leaves(statement: &Statement) -> bool {
    match statement {
        Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => true,
        Statement::BlockStatement(block) => block.body.last().is_some_and(leaves),
        Statement::IfStatement(branch) => leaves(&branch.consequent) && branch.alternate.as_ref().is_some_and(leaves),
        Statement::TryStatement(attempt) => {
            attempt.block.body.last().is_some_and(leaves)
                && attempt.handler.as_ref().is_none_or(|handler| handler.body.body.last().is_some_and(leaves))
        }
        _ => false,
    }
}

/// `invariant(typeof window === 'undefined')`, after which only the server goes on.
fn asserts_server(module: &Module, expression: &Expression) -> bool {
    let Expression::CallExpression(call) = expression.get_inner_expression() else {
        return false;
    };
    let asserts = matches!(call.callee.get_inner_expression(), Expression::Identifier(name)
        if matches!(name.name.as_str(), "invariant" | "assert"));
    let test = call.arguments.first().and_then(Argument::as_expression);
    asserts && test.is_some_and(|test| side(module, test, 0) == Some(Side::Server))
}

/// An earlier `if (typeof window !== 'undefined') return` of the same block.
fn left_before(module: &Module, statements: &[Statement], span: Span) -> bool {
    statements.iter().take_while(|statement| statement.span().end <= span.start).any(|statement| match statement {
        Statement::IfStatement(branch) => {
            let browser_leaves = side(module, &branch.test, 0) == Some(Side::Browser)
                && !is_joined(module, &branch.test)
                && leaves(&branch.consequent);
            let server_stays = side(module, &branch.test, 0) == Some(Side::Server)
                && branch.alternate.as_ref().is_some_and(|other| leaves(other));
            browser_leaves || server_stays
        }
        Statement::ExpressionStatement(plain) => asserts_server(module, &plain.expression),
        _ => false,
    })
}

/// The test also asks something else, so its opposite says nothing about where the code runs.
fn is_joined(module: &Module, test: &Expression) -> bool {
    match test.get_inner_expression() {
        Expression::LogicalExpression(logical) => {
            let browser = |each: &Expression| side(module, each, 0) == Some(Side::Browser) && !is_joined(module, each);
            logical.operator != LogicalOperator::And || !browser(&logical.left) || !browser(&logical.right)
        }
        _ => false,
    }
}

fn only_on_server(module: &Module, above: AstKind, span: Span) -> bool {
    let branches = |test: &Expression, then: Span, otherwise: Option<Span>| match side(module, test, 0) {
        Some(Side::Server) => within(then, span),
        Some(Side::Browser) => !is_joined(module, test) && otherwise.is_some_and(|branch| within(branch, span)),
        None => false,
    };
    match above {
        AstKind::IfStatement(branch) => {
            branches(&branch.test, branch.consequent.span(), branch.alternate.as_ref().map(|other| other.span()))
        }
        AstKind::ConditionalExpression(choice) => {
            branches(&choice.test, choice.consequent.span(), Some(choice.alternate.span()))
        }
        AstKind::LogicalExpression(logical) if within(logical.right.span(), span) => match logical.operator {
            LogicalOperator::And => side(module, &logical.left, 0) == Some(Side::Server),
            LogicalOperator::Or => {
                side(module, &logical.left, 0) == Some(Side::Browser) && !is_joined(module, &logical.left)
            }
            LogicalOperator::Coalesce => false,
        },
        AstKind::FunctionBody(body) => {
            body.directives.iter().any(|directive| directive.directive.as_str() == "use server")
                || left_before(module, &body.statements, span)
        }
        AstKind::BlockStatement(block) => left_before(module, &block.body, span),
        AstKind::Program(program) => left_before(module, &program.body, span),
        _ => false,
    }
}
