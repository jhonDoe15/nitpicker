//! Code that only runs on the server: the branches of a test such as `typeof window === 'undefined'`.
use super::module::Module;
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, Statement};
use oxc_semantic::NodeId;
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
    match plain.trim_start_matches("is").trim_start_matches("on").trim_start_matches("running") {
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
        Expression::StaticMemberExpression(member) => member.property.name == "window",
        Expression::UnaryExpression(unary) => {
            unary.operator == UnaryOperator::Typeof && is_browser_global(&unary.argument)
        }
        _ => false,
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
            let compared = [(&binary.left, &binary.right), (&binary.right, &binary.left)]
                .into_iter()
                .find(|(one, other)| is_browser_global(one) && is_undefined(other));
            match binary.operator {
                BinaryOperator::Equality | BinaryOperator::StrictEquality => compared.map(|_| Side::Server),
                BinaryOperator::Inequality | BinaryOperator::StrictInequality => compared.map(|_| Side::Browser),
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
            init.and_then(|init| side(module, init, aliases + 1)).or_else(|| named_side(identifier.name.as_str()))
        }
        Expression::StaticMemberExpression(member) => named_side(member.property.name.as_str()),
        _ => None,
    }
}

fn within(outer: Span, inner: Span) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

fn leaves(statement: &Statement) -> bool {
    match statement {
        Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => true,
        Statement::BlockStatement(block) => block.body.last().is_some_and(leaves),
        _ => false,
    }
}

/// An earlier `if (typeof window !== 'undefined') return` of the same block.
fn left_before(module: &Module, statements: &[Statement], span: Span) -> bool {
    statements.iter().take_while(|statement| statement.span().end <= span.start).any(|statement| match statement {
        Statement::IfStatement(branch) => {
            let browser_leaves = side(module, &branch.test, 0) == Some(Side::Browser)
                && !is_joined(&branch.test)
                && leaves(&branch.consequent);
            let server_stays = side(module, &branch.test, 0) == Some(Side::Server)
                && branch.alternate.as_ref().is_some_and(|other| leaves(other));
            browser_leaves || server_stays
        }
        _ => false,
    })
}

/// The test also asks something else, so its opposite says nothing about where the code runs.
fn is_joined(test: &Expression) -> bool {
    matches!(test.get_inner_expression(), Expression::LogicalExpression(_))
}

fn only_on_server(module: &Module, above: AstKind, span: Span) -> bool {
    let branches = |test: &Expression, then: Span, otherwise: Option<Span>| match side(module, test, 0) {
        Some(Side::Server) => within(then, span),
        Some(Side::Browser) => !is_joined(test) && otherwise.is_some_and(|branch| within(branch, span)),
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
            LogicalOperator::Or => side(module, &logical.left, 0) == Some(Side::Browser) && !is_joined(&logical.left),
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

/// The node is in code that the browser never runs.
pub fn is_server_only(module: &Module, id: NodeId) -> bool {
    let nodes = module.semantic.nodes();
    let span = nodes.kind(id).span();
    nodes.ancestors(id).any(|above| only_on_server(module, above.kind(), span))
}
