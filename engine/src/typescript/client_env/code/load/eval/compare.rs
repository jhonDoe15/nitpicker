//! Operators on values that are known in part.
use super::super::values::{Evaluated, State, Val};
use super::Eval;
use oxc_ast::ast::{BinaryExpression, Expression, UnaryExpression};
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UnaryOperator};

const BROWSER_VALUES: [&str; 7] = [
    "window",
    "document",
    "navigator",
    "location",
    "localStorage",
    "self",
    "globalThis",
];
const GLOBAL_OBJECTS: [&str; 3] = ["window", "self", "globalThis"];

/// Whether the two are strictly equal, when that is certain.
fn strictly(left: &State, right: &State) -> Option<bool> {
    let is_nothing = |state: &State| matches!(state, State::Undefined | State::Null);
    match (left, right) {
        (State::Unknown, _) | (_, State::Unknown) => None,
        (State::Undefined, State::Undefined) | (State::Null, State::Null) => Some(true),
        (State::Text(one), State::Text(other)) => Some(one == other),
        (State::Bool(one), State::Bool(other)) => Some(one == other),
        (State::Number(one), State::Number(other)) => Some(one == other),
        (State::Positive, State::Number(0)) | (State::Number(0), State::Positive) => Some(false),
        _ if is_nothing(left) || is_nothing(right) => Some(false),
        _ => None,
    }
}

fn compared(operator: BinaryOperator, left: &Val, right: &Val) -> Option<bool> {
    let loosely = || {
        if left.is_nothing() && right.is_nothing() {
            Some(true)
        } else {
            strictly(&left.state, &right.state)
        }
    };
    let ordered = |test: fn(&usize, &usize) -> bool| match (&left.state, &right.state) {
        (State::Number(one), State::Number(other)) => Some(test(one, other)),
        (State::Positive, State::Number(other)) if test(&1, other) == test(&usize::MAX, other) => Some(test(&1, other)),
        (State::Number(one), State::Positive) if test(one, &1) == test(one, &usize::MAX) => Some(test(one, &1)),
        _ => None,
    };
    match operator {
        BinaryOperator::Equality => loosely(),
        BinaryOperator::Inequality => loosely().map(|same| !same),
        BinaryOperator::StrictEquality => strictly(&left.state, &right.state),
        BinaryOperator::StrictInequality => strictly(&left.state, &right.state).map(|same| !same),
        BinaryOperator::LessThan => ordered(usize::lt),
        BinaryOperator::LessEqualThan => ordered(usize::le),
        BinaryOperator::GreaterThan => ordered(usize::gt),
        BinaryOperator::GreaterEqualThan => ordered(usize::ge),
        _ => None,
    }
}

impl<'b> Eval<'_, 'b> {
    /// `window`, `globalThis.document` and the like, which every browser has.
    pub(super) fn is_browser_value(&self, expression: &Expression) -> bool {
        match expression.get_inner_expression() {
            Expression::Identifier(name) => {
                BROWSER_VALUES.contains(&name.name.as_str()) && self.module.symbol(name).is_none()
            }
            Expression::StaticMemberExpression(member) => {
                BROWSER_VALUES.contains(&member.property.name.as_str())
                    && matches!(member.object.get_inner_expression(), Expression::Identifier(object)
                        if GLOBAL_OBJECTS.contains(&object.name.as_str()) && self.module.symbol(object).is_none())
            }
            _ => false,
        }
    }

    pub(super) fn binary(&mut self, binary: &'b BinaryExpression<'b>) -> Evaluated {
        let (left, right) = (self.value(&binary.left)?, self.value(&binary.right)?);
        if binary.operator == BinaryOperator::In {
            let is_there = matches!(&left.state, State::Text(name) if BROWSER_VALUES.contains(&name.as_str()))
                && self.is_browser_value(&binary.right);
            return Ok(if is_there { Val::truthy(true) } else { Val::unknown() });
        }
        Ok(match compared(binary.operator, &left, &right) {
            Some(truth) => Val::truthy(truth).because(&left.causes).because(&right.causes),
            None => Val::unknown(),
        })
    }

    pub(super) fn unary(&mut self, unary: &'b UnaryExpression<'b>) -> Evaluated {
        if unary.operator == UnaryOperator::Typeof && self.is_browser_value(&unary.argument) {
            return Ok(Val::of(State::Text("object".to_string())));
        }
        let value = self.value(&unary.argument)?;
        Ok(match (unary.operator, value.truth()) {
            (UnaryOperator::Typeof, _) if value.is_undefined() => {
                Val::of(State::Text("undefined".to_string())).because(&value.causes)
            }
            (UnaryOperator::LogicalNot, Some(truth)) => Val::truthy(!truth).because(&value.causes),
            _ => Val::unknown(),
        })
    }

    pub(super) fn logical(&mut self, operator: LogicalOperator, left: Val, right: &'b Expression<'b>) -> Evaluated {
        let goes_on = match operator {
            LogicalOperator::And => left.truth(),
            LogicalOperator::Or => left.truth().map(|truth| !truth),
            LogicalOperator::Coalesce => match left.state {
                State::Unknown => None,
                _ => Some(left.is_nothing()),
            },
        };
        match goes_on {
            Some(true) => match self.given(&left.causes, |eval| eval.value(right)) {
                Ok(value) => Ok(value.under(&left.causes)),
                Err(thrown) => Err(thrown.under(&left.causes)),
            },
            Some(false) => Ok(left),
            None => Ok(Val::unknown()),
        }
    }
}
