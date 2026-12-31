//! Which literals are plain data: values and nested literals of values, with no code in them.
use crate::typescript::tree::Tree;
use oxc_ast::AstKind;
use oxc_syntax::operator::UnaryOperator;

/// A name, a literal value, `this`, or a property of one, under any parentheses and `!`.
pub fn is_simple(tree: &Tree, index: u32) -> bool {
    let mut at = index;
    loop {
        match tree.kind(at) {
            AstKind::StaticMemberExpression(_)
            | AstKind::PrivateFieldExpression(_)
            | AstKind::ParenthesizedExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::ChainExpression(_) => match tree.children(at).next() {
                Some(inner) => at = inner,
                None => return false,
            },
            AstKind::IdentifierReference(_)
            | AstKind::StringLiteral(_)
            | AstKind::NumericLiteral(_)
            | AstKind::BooleanLiteral(_)
            | AstKind::NullLiteral(_)
            | AstKind::ThisExpression(_) => return true,
            AstKind::TemplateLiteral(template) => return template.expressions.is_empty(),
            AstKind::UnaryExpression(unary) => {
                return matches!(
                    unary.operator,
                    UnaryOperator::UnaryPlus
                        | UnaryOperator::UnaryNegation
                        | UnaryOperator::BitwiseNot
                        | UnaryOperator::LogicalNot
                ) && tree
                    .children(at)
                    .next()
                    .is_some_and(|operand| matches!(tree.kind(operand), AstKind::NumericLiteral(_)));
            }
            _ => return false,
        }
    }
}

/// An array or object literal, which on the left of `=` is a target in oxc's tree and a literal in the compiler's.
pub fn is_literal(kind: AstKind) -> bool {
    is_array(kind) || matches!(kind, AstKind::ObjectExpression(_) | AstKind::ObjectAssignmentTarget(_))
}

fn is_array(kind: AstKind) -> bool {
    matches!(kind, AstKind::ArrayExpression(_) | AstKind::ArrayAssignmentTarget(_))
}

/// The value of `key: value`; nothing for a shorthand, a method, an accessor or a spread.
fn assigned(tree: &Tree, index: u32) -> Option<u32> {
    let plain = match tree.kind(index) {
        AstKind::ObjectProperty(property) => {
            !property.shorthand && !crate::typescript::structure::shape::is_method_property(property)
        }
        AstKind::AssignmentTargetPropertyProperty(_) => true,
        _ => false,
    };
    if plain { tree.children(index).last() } else { None }
}

struct Value {
    index: u32,
    /// The value stands in a literal that is an element of an array: a row of a table.
    in_row: bool,
}

/// What a row builds its cells from: the arguments of a call, the parts of a template.
fn row_parts(tree: &Tree, value: &Value) -> Option<Vec<u32>> {
    let index = match tree.kind(value.index) {
        AstKind::ChainExpression(_) => tree.children(value.index).next()?,
        _ => value.index,
    };
    match tree.kind(index) {
        AstKind::TemplateLiteral(_) => Some(
            tree.children(index)
                .filter(|child| !matches!(tree.kind(*child), AstKind::TemplateElement(_)))
                .collect(),
        ),
        AstKind::CallExpression(call) if value.in_row => {
            let children: Vec<u32> = tree.children(index).collect();
            let callee = *children.first()?;
            is_simple(tree, callee).then(|| children[children.len() - call.arguments.len()..].to_vec())
        }
        _ => None,
    }
}

fn parts(tree: &Tree, value: &Value, drops_rows: bool) -> Option<Vec<Value>> {
    let index = value.index;
    if is_simple(tree, index) {
        return Some(Vec::new());
    }
    let plain = |found: Vec<u32>| found.into_iter().map(|index| Value { index, in_row: false }).collect();
    if drops_rows && let Some(found) = row_parts(tree, value) {
        return Some(plain(found));
    }
    let kind = tree.kind(index);
    if let AstKind::ArrayAssignmentTarget(target) = kind
        && target.elements.iter().any(Option::is_none)
    {
        return None;
    }
    let in_row = tree.parent(index).is_some_and(|parent| is_array(tree.kind(parent)));
    let held = |index| Value { index, in_row };
    if is_array(kind) {
        return Some(tree.children(index).map(held).collect());
    }
    if is_literal(kind) {
        return tree
            .children(index)
            .map(|property| assigned(tree, property).map(held))
            .collect();
    }
    None
}

pub fn is_data_value(tree: &Tree, index: u32, drops_rows: bool) -> bool {
    let mut pending = vec![Value { index, in_row: false }];
    while let Some(value) = pending.pop() {
        match parts(tree, &value, drops_rows) {
            Some(found) => pending.extend(found),
            None => return false,
        }
    }
    true
}
