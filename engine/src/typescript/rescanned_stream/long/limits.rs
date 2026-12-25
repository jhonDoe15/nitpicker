//! A limit of at most a mebibyte, or one that the file does not show, keeps what is kept short.
use super::super::adds::Add;
use super::super::sources::{Place, Sources, argument, method};
use super::length::{Lengths, is_relational, measures};
use oxc_ast::AstKind;
use oxc_ast::ast::{BinaryExpression, Expression, Statement};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::{AssignmentOperator, BinaryOperator, UnaryOperator};

pub const SHORT: f64 = 1_048_576.0;
/// A smaller number is a flag or the size of a header, no limit on a message.
const LEAST: f64 = 64.0;
const MAX_DEPTH: usize = 4;
const LEAVING: [&str; 7] = ["destroy", "kill", "end", "close", "abort", "exit", "cancel"];
const ASSERTS: [&str; 3] = ["assert", "invariant", "ok"];

/// The number a bound is written as, when the file shows it.
pub fn value<'b>(sources: &Sources<'b>, bound: &'b Expression<'b>, depth: usize) -> Option<f64> {
    match bound.get_inner_expression() {
        Expression::NumericLiteral(literal) => Some(literal.value),
        Expression::BinaryExpression(sum) if depth < MAX_DEPTH => {
            let (left, right) = (
                value(sources, &sum.left, depth + 1)?,
                value(sources, &sum.right, depth + 1)?,
            );
            match sum.operator {
                BinaryOperator::Addition => Some(left + right),
                BinaryOperator::Subtraction => Some(left - right),
                BinaryOperator::Multiplication => Some(left * right),
                BinaryOperator::Exponential => Some(left.powf(right)),
                BinaryOperator::ShiftLeft => Some(left * 2f64.powf(right)),
                _ => None,
            }
        }
        Expression::Identifier(name) if depth < MAX_DEPTH => {
            value(sources, sources.nodes.initializer(name)?, depth + 1)
        }
        _ => None,
    }
}

struct Limits<'s, 'b> {
    sources: &'s Sources<'b>,
    lengths: &'s Lengths,
    add: &'s Add,
    /// The kept place, and what it is set from: `rest` in `kept = rest`.
    places: Vec<Place>,
}

/// Which side of a comparison says it: the message is larger than the bound, or it is not.
#[derive(Clone, Copy, PartialEq)]
enum Says {
    Larger,
    Within,
}

impl<'b> Limits<'_, 'b> {
    fn is_sized(&self, measured: &'b Expression<'b>) -> bool {
        self.places.iter().any(|place| measures(self.sources, measured, place))
            || self.lengths.is_length(self.sources, measured)
            || self.lengths.is_counter(self.sources, measured)
    }

    fn compares(&self, compare: &'b BinaryExpression<'b>, says: Says) -> bool {
        let greater = matches!(
            compare.operator,
            BinaryOperator::GreaterThan | BinaryOperator::GreaterEqualThan
        );
        let (measured, bound) = if greater == (says == Says::Larger) {
            (&compare.left, &compare.right)
        } else {
            (&compare.right, &compare.left)
        };
        let other = !self.places.iter().any(|place| measures(self.sources, bound, place))
            && !self.lengths.is_length(self.sources, bound);
        self.is_sized(measured)
            && other
            && value(self.sources, bound, 0).is_none_or(|bound| (LEAST..=SHORT).contains(&bound))
    }

    /// Whether a condition says that something of the message is larger, or is within, a small bound.
    fn says(&self, test: &'b Expression<'b>, says: Says) -> bool {
        self.says_within(test, says, 0)
    }

    /// Only calls are counted: a helper may answer with a call of itself.
    fn says_within(&self, test: &'b Expression<'b>, says: Says, calls: usize) -> bool {
        match test.get_inner_expression() {
            Expression::LogicalExpression(both) => {
                self.says_within(&both.left, says, calls) || self.says_within(&both.right, says, calls)
            }
            Expression::UnaryExpression(not) if not.operator == UnaryOperator::LogicalNot => {
                let other = if says == Says::Larger {
                    Says::Within
                } else {
                    Says::Larger
                };
                self.says_within(&not.argument, other, calls)
            }
            Expression::BinaryExpression(compare) if is_relational(compare) => self.compares(compare, says),
            Expression::CallExpression(call) if calls < MAX_DEPTH => {
                let answer = self.sources.answer(&call.callee);
                answer.is_some_and(|answer| self.says_within(answer, says, calls + 1))
            }
            _ => false,
        }
    }

    /// Throws, leaves, closes the source or cuts the kept text.
    fn stops(&self, branch: &Statement) -> bool {
        self.sources.nodes.within(branch.span()).any(|(_, kind)| match kind {
            AstKind::ReturnStatement(_) | AstKind::ThrowStatement(_) => true,
            AstKind::BreakStatement(_) | AstKind::ContinueStatement(_) => true,
            AstKind::CallExpression(call) => method(call).is_some_and(|(name, _)| LEAVING.contains(&name)),
            AstKind::AssignmentExpression(set) => self.sources.nodes.text(set.left.span()) == self.add.name,
            _ => false,
        })
    }

    fn has_branch(&self) -> bool {
        self.sources.index.branches.iter().any(|branch| {
            self.says(&branch.test, Says::Larger) && self.stops(&branch.consequent)
                || self.says(&branch.test, Says::Within)
                    && branch.alternate.as_ref().is_some_and(|other| self.stops(other))
        })
    }

    /// `assert(size <= 65536)`.
    fn has_assert(&self) -> bool {
        self.sources.index.calls.iter().copied().any(|call| {
            let name = match call.callee.get_inner_expression() {
                Expression::Identifier(name) => name.name.as_str(),
                _ => method(call).map_or("", |(name, _)| name),
            };
            ASSERTS.contains(&name) && argument(call, 0).is_some_and(|test| self.says(test, Says::Within))
        })
    }

    /// `kept = kept.length > 65536 ? '' : kept`.
    fn has_choice(&self) -> bool {
        self.sources.index.assignments.iter().any(|set| {
            let Expression::ConditionalExpression(either) = set.right.get_inner_expression() else {
                return false;
            };
            self.sources.nodes.text(set.left.span()) == self.add.name
                && (self.says(&either.test, Says::Larger) || self.says(&either.test, Says::Within))
        })
    }

    /// `left -= chunk.length` with `if (left < 0)` that stops.
    fn has_budget(&self) -> bool {
        self.sources.index.assignments.iter().any(|set| {
            let spent = self.sources.nodes.text(set.right.span());
            let measured = spent.ends_with(".length") || spent.ends_with(".byteLength");
            if set.operator != AssignmentOperator::Subtraction || !measured {
                return false;
            }
            let left = self.sources.target(&set.left);
            self.sources.index.branches.iter().any(|branch| {
                let Expression::BinaryExpression(compare) = branch.test.get_inner_expression() else {
                    return false;
                };
                matches!(
                    compare.operator,
                    BinaryOperator::LessThan | BinaryOperator::LessEqualThan
                ) && self.sources.place(&compare.left) == left
                    && self.stops(&branch.consequent)
                    && self
                        .sources
                        .values(&compare.left)
                        .first()
                        .is_none_or(|start| value(self.sources, start, 0).is_none_or(|start| start <= SHORT))
            })
        })
    }

    /// `-4096`, `kept.length - 4096` or `Math.max(0, kept.length - 4096)` as where the last part starts.
    fn is_near_end(&self, start: &'b Expression<'b>) -> bool {
        let short = |size: &'b Expression<'b>| value(self.sources, size, 0).is_none_or(|size| size <= SHORT);
        match start.get_inner_expression() {
            Expression::UnaryExpression(minus) => {
                minus.operator == UnaryOperator::UnaryNegation && short(&minus.argument)
            }
            Expression::BinaryExpression(less) => {
                less.operator == BinaryOperator::Subtraction
                    && measures(self.sources, &less.left, &self.add.place)
                    && short(&less.right)
            }
            Expression::CallExpression(call) => {
                method(call).is_some_and(|(name, _)| name == "max")
                    && (0..call.arguments.len()).any(|at| argument(call, at).is_some_and(|each| self.is_near_end(each)))
            }
            _ => false,
        }
    }

    /// `kept = kept.slice(-4096)` keeps the last part only.
    fn keeps_last(&self, set: Span) -> bool {
        self.sources.nodes.within(set).any(|(_, kind)| {
            let AstKind::CallExpression(call) = kind else {
                return false;
            };
            let Some(("slice" | "subarray" | "substring", object)) = method(call) else {
                return false;
            };
            call.arguments.len() == 1
                && self.sources.is_whole(object, &self.add.place)
                && argument(call, 0).is_some_and(|start| self.is_near_end(start))
        })
    }

    fn has_cut(&self) -> bool {
        self.sources
            .index
            .assignments
            .iter()
            .any(|set| self.sources.nodes.text(set.left.span()) == self.add.name && self.keeps_last(set.right.span()))
    }
}

/// The parameters of the functions of the file that are handed one of the places.
fn handed(sources: &Sources, places: &[Place]) -> Vec<Place> {
    let calls = sources.index.calls.iter().copied();
    let found = calls.flat_map(|call| {
        let function = sources.function_of(&call.callee);
        let passed = call.arguments.iter().enumerate().filter_map(move |(at, argument)| {
            let passed = sources.place(argument.as_expression()?)?;
            places.contains(&passed).then_some(())?;
            sources.parameter_place(function?, at)
        });
        passed.collect::<Vec<_>>()
    });
    found.collect()
}

pub fn is_bounded<'b>(sources: &Sources<'b>, lengths: &Lengths, add: &Add) -> bool {
    let rests = sources
        .index
        .assignments
        .iter()
        .filter_map(|set| (sources.nodes.text(set.left.span()) == add.name).then(|| sources.place(&set.right))?);
    let mut places: Vec<Place> = [add.place.clone()].into_iter().chain(rests).collect();
    places.extend(handed(sources, &places));
    let limits = Limits {
        sources,
        lengths,
        add,
        places,
    };
    limits.has_branch() || limits.has_assert() || limits.has_choice() || limits.has_budget() || limits.has_cut()
}
