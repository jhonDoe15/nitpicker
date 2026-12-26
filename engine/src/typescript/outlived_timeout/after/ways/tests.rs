//! Which way a test goes once the time is over.
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::{At, Name};
use crate::typescript::outlived_timeout::world::names::Value;
use oxc_ast::AstKind;
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UnaryOperator};
use regex::Regex;
use std::sync::LazyLock;

/// A variable that holds what the wait gives after the timeout.
#[derive(Debug)]
pub struct Known<'w> {
    pub name: Name<'w>,
    pub value: At<'w>,
}

/// A value that a test can be worked out for.
#[derive(Clone, Debug, PartialEq)]
pub enum Plain {
    Nothing,
    Truth(bool),
    Text(String),
    Number(f64),
    Object,
    /// A value of its own, such as `Symbol('late')`.
    Mark((usize, usize)),
}

impl Plain {
    fn is_true(&self) -> bool {
        match self {
            Plain::Nothing => false,
            Plain::Truth(truth) => *truth,
            Plain::Text(text) => !text.is_empty(),
            Plain::Number(number) => *number != 0.0,
            Plain::Object | Plain::Mark(_) => true,
        }
    }
}

impl<'w> World<'w> {
    pub fn plain(&self, at: At<'w>) -> Option<Plain> {
        if let AstKind::ReturnStatement(_) = at.kind() {
            return Some(Plain::Nothing);
        }
        let code = match self.value(at) {
            Value::Code(code) => code,
            Value::Global(name) if name == "undefined" => return Some(Plain::Nothing),
            _ => return None,
        };
        match code.kind() {
            AstKind::NullLiteral(_) => Some(Plain::Nothing),
            AstKind::BooleanLiteral(it) => Some(Plain::Truth(it.value)),
            AstKind::NumericLiteral(it) => Some(Plain::Number(it.value)),
            AstKind::StringLiteral(it) => Some(Plain::Text(it.value.as_str().unwrap_or_default().to_string())),
            AstKind::ObjectExpression(_) | AstKind::ArrayExpression(_) => Some(Plain::Object),
            AstKind::NewExpression(_) => Some(Plain::Mark(code.key())),
            AstKind::CallExpression(_) if code.called() == "Symbol" => Some(Plain::Mark(code.key())),
            _ => None,
        }
    }

    /// The value of an expression that reads the known variable, or a constant.
    fn read(&self, at: At<'w>, known: Option<&Known<'w>>) -> Option<Plain> {
        let Some(known) = known else { return self.plain(at) };
        if at.name() == Some(known.name) {
            return self.plain(known.value);
        }
        if let Some((object, name)) = at.member()
            && object.name() == Some(known.name)
        {
            let shown = self.object(known.value).filter(|object| self.is_shown(*object))?;
            return self
                .property(shown, name)
                .map_or(Some(Plain::Nothing), |value| self.plain(value));
        }
        self.plain(at)
    }

    /// Whether a test holds after the timeout, or `None` when it cannot be told.
    pub fn holds(&self, test: At<'w>, error: Option<Name<'w>>, known: Option<&Known<'w>>) -> Option<bool> {
        let test = test.bare();
        let is_about = |error: Name<'w>| Self::is_from(test, &|name| name == error, (0, true));
        match test.kind() {
            AstKind::UnaryExpression(it) if it.operator == UnaryOperator::LogicalNot => {
                self.holds(test.to(&it.argument), error, known).map(|holds| !holds)
            }
            AstKind::LogicalExpression(it) => {
                let left = self.holds(test.to(&it.left), error, known);
                let right = self.holds(test.to(&it.right), error, known);
                match (it.operator, left, right) {
                    (LogicalOperator::And, Some(false), _) | (LogicalOperator::And, _, Some(false)) => Some(false),
                    (LogicalOperator::And, Some(true), Some(true)) => Some(true),
                    (LogicalOperator::Or, Some(true), _) | (LogicalOperator::Or, _, Some(true)) => Some(true),
                    (LogicalOperator::Or, Some(false), Some(false)) => Some(false),
                    _ => None,
                }
            }
            AstKind::BinaryExpression(it) if !error.is_some_and(is_about) => {
                let left = self.read(test.to(&it.left).bare(), known)?;
                let right = self.read(test.to(&it.right).bare(), known)?;
                known.filter(|known| test.reads(known.name))?;
                match it.operator {
                    BinaryOperator::StrictEquality | BinaryOperator::Equality => Some(left == right),
                    BinaryOperator::StrictInequality | BinaryOperator::Inequality => Some(left != right),
                    _ => None,
                }
            }
            _ => {
                if error.as_ref().is_some_and(|error| is_about(*error)) {
                    is_about_time(test.text())
                } else {
                    known.filter(|known| test.reads(known.name))?;
                    self.read(test, known).map(|value| value.is_true())
                }
            }
        }
    }
}

/// `error instanceof TimeoutError`, `error.name !== 'TimeoutError'`.
fn is_about_time(test: &str) -> Option<bool> {
    static TIME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)time[d_\s-]*out|too[_\s-]?(?:slow|late|long)|deadline|etimedout").expect("pattern")
    });
    TIME.is_match(test).then(|| !test.contains("!="))
}
