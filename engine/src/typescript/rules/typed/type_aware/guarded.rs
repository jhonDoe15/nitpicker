//! `x` checked, `this.skip()` called, then `x!`: whether the compiler takes such a `skip` of a `function`
//! expression to never return depends on what it was asked before. See `docs/internals/presets/typescript.md`.
use tsrs_ast::{Kind, Node, SourceFile};
use tsrs_core::P;

fn end(node: P<Node>) -> usize {
    node.end().expect_source("parsed node") as usize
}

/// The node's source without the comments and blanks before it, and without any blank inside it.
fn written(file: P<SourceFile>, node: P<Node>) -> String {
    let start = node.pos().expect_source("parsed node") as usize;
    let mut text = file.text()[start..end(node)].trim_start();
    loop {
        let after = match (text.strip_prefix("//"), text.strip_prefix("/*")) {
            (Some(line), _) => line.split_once('\n').map(|(_, after)| after),
            (_, Some(block)) => block.split_once("*/").map(|(_, after)| after),
            _ => break,
        };
        text = after.unwrap_or_default().trim_start();
    }
    text.split_whitespace().collect()
}

/// `x` of `typeof x !== 'function'`, `typeof x === 'undefined'`, `!x`, `x === undefined` or `x == null`.
fn checked(condition: P<Node>) -> Option<P<Node>> {
    match condition.kind() {
        Kind::PrefixUnaryExpression => {
            let not = condition.as_prefix_unary_expression();
            (not.operator == Kind::ExclamationToken).then_some(not.operand)
        }
        Kind::BinaryExpression => {
            let left = condition.as_binary_expression().left;
            match left.kind() {
                Kind::TypeOfExpression => Some(left.as_type_of_expression().expression),
                _ => Some(left),
            }
        }
        _ => None,
    }
}

fn is_this_skip(file: P<SourceFile>, statement: P<Node>) -> bool {
    if statement.kind() == Kind::Block {
        return statement.statements().iter().any(|inner| is_this_skip(file, *inner));
    }
    statement.kind() == Kind::ExpressionStatement
        && statement
            .expression()
            .is_some_and(|call| written(file, call) == "this.skip()")
}

fn skips_without(file: P<SourceFile>, statement: P<Node>, asserted: &str) -> bool {
    if statement.kind() != Kind::IfStatement {
        return false;
    }
    let branch = statement.as_if_statement();
    is_this_skip(file, branch.then_statement)
        && checked(branch.expression).is_some_and(|operand| written(file, operand) == asserted)
}

/// Whether the non-null assertion `node` follows such a guard in a `function` expression.
pub fn follows_skip_guard(file: P<SourceFile>, node: P<Node>) -> bool {
    let Some(expression) = node.expression() else {
        return false;
    };
    let asserted = written(file, expression);
    let mut current = node;
    let mut guarded = false;
    while let Some(parent) = current.parent() {
        if parent.kind() == Kind::Block {
            let mut earlier = parent
                .statements()
                .iter()
                .take_while(|statement| end(**statement) <= end(current));
            guarded = guarded || earlier.any(|statement| skips_without(file, *statement, &asserted));
        }
        match parent.kind() {
            Kind::FunctionExpression => return guarded,
            Kind::FunctionDeclaration | Kind::MethodDeclaration | Kind::Constructor => return false,
            Kind::GetAccessor | Kind::SetAccessor => return false,
            _ => current = parent,
        }
    }
    false
}
