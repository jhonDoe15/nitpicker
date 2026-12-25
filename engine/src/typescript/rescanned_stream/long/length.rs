//! Lengths that come from the data: fields of 32 bits or more and `Content-Length`, and where they are compared with
//! what has arrived.
use super::super::sources::{Place, Sources, argument, method};
use super::header::from_header;
use super::limits::{SHORT, value};
use oxc_ast::AstKind;
use oxc_ast::ast::{BinaryExpression, CallExpression, Expression};
use oxc_semantic::NodeId;
use oxc_span::GetSpan;
use oxc_syntax::operator::{AssignmentOperator, BinaryOperator, UnaryOperator};
use std::collections::HashSet;

const WIDE_READS: [&str; 10] = [
    "readUInt32BE",
    "readUInt32LE",
    "readInt32BE",
    "readInt32LE",
    "readBigUInt64BE",
    "readBigUInt64LE",
    "getUint32",
    "getInt32",
    "getBigUint64",
    "getBigInt64",
];
/// A mask or a shift that leaves at most this many bits keeps a number short.
const SHORT_MASK: f64 = 16_777_215.0;
const DROPPED_BITS: f64 = 8.0;

#[derive(Default)]
pub struct Lengths {
    /// Variables, members of `this` and `state.length` that hold such a length.
    pub(super) held: HashSet<Place>,
    /// Members of other objects that hold one, each as the last name of its object and its own.
    pub(super) fields: HashSet<(String, String)>,
    /// Functions of the file that return one.
    pub(super) returns: HashSet<NodeId>,
    /// Functions of the file that return an object with a member that holds one.
    pub(super) returned_fields: HashSet<(NodeId, String)>,
    pub(super) header: bool,
}

pub fn is_measure(name: &str) -> bool {
    matches!(name, "length" | "byteLength")
}

pub fn is_relational(compare: &BinaryExpression) -> bool {
    matches!(
        compare.operator,
        BinaryOperator::LessThan
            | BinaryOperator::LessEqualThan
            | BinaryOperator::GreaterThan
            | BinaryOperator::GreaterEqualThan
    )
}

/// Whether the size of a place is taken anywhere in an expression.
pub fn measures<'b>(sources: &Sources<'b>, expression: &Expression, place: &Place) -> bool {
    sources.nodes.within(expression.span()).any(|(_, kind)| match kind {
        AstKind::StaticMemberExpression(member) => {
            is_measure(&member.property.name) && sources.place(&member.object).as_ref() == Some(place)
        }
        AstKind::CallExpression(call) => {
            method(call).is_some_and(|(name, _)| name == "byteLength")
                && argument(call, 0).is_some_and(|sized| sources.is_whole(sized, place))
        }
        _ => false,
    })
}

/// `header` of `header`, `this.header` or `frame.header`.
pub fn last_name<'b>(object: &'b Expression) -> Option<&'b str> {
    match object.get_inner_expression() {
        Expression::Identifier(name) => Some(name.name.as_str()),
        Expression::StaticMemberExpression(member) => Some(member.property.name.as_str()),
        _ => None,
    }
}

/// Whether what an operator leaves of a number is short, whatever the number was.
fn cuts_short<'b>(sources: &Sources<'b>, sum: &'b BinaryExpression<'b>) -> bool {
    let small = |side: &'b Expression<'b>, most: f64| value(sources, side, 0).is_some_and(|value| value <= most);
    match sum.operator {
        BinaryOperator::BitwiseAnd => small(&sum.right, SHORT_MASK) || small(&sum.left, SHORT_MASK),
        BinaryOperator::Remainder => small(&sum.right, SHORT),
        BinaryOperator::ShiftRight | BinaryOperator::ShiftRightZeroFill => {
            value(sources, &sum.right, 0).is_some_and(|bits| bits >= DROPPED_BITS)
        }
        _ => false,
    }
}

impl Lengths {
    fn is_held(&self, sources: &Sources, expression: &Expression) -> bool {
        sources
            .place(expression)
            .is_some_and(|place| self.held.contains(&place))
    }

    fn is_field(&self, object: &Expression, property: &str) -> bool {
        last_name(object).is_some_and(|owner| self.fields.contains(&(owner.to_string(), property.to_string())))
    }

    /// Arithmetic on a length that was read from the data.
    pub fn is_length<'b>(&self, sources: &Sources<'b>, value: &'b Expression<'b>) -> bool {
        let is = |inner: &'b Expression<'b>| self.is_length(sources, inner);
        match value.get_inner_expression() {
            found @ (Expression::Identifier(_) | Expression::PrivateFieldExpression(_)) => self.is_held(sources, found),
            found @ Expression::StaticMemberExpression(member) => {
                let property = member.property.name.as_str();
                self.is_held(sources, found) || self.is_field(&member.object, property)
            }
            Expression::BinaryExpression(sum) => {
                !is_relational(sum) && !cuts_short(sources, sum) && (is(&sum.left) || is(&sum.right))
            }
            Expression::LogicalExpression(either) => is(&either.left) || is(&either.right),
            Expression::ConditionalExpression(either) => is(&either.consequent) || is(&either.alternate),
            Expression::UnaryExpression(plus) if plus.operator == UnaryOperator::UnaryPlus => {
                is(&plus.argument) || self.header && from_header(sources, plus.node_id(), &plus.argument)
            }
            Expression::CallExpression(call) => self.is_returned(sources, call),
            _ => false,
        }
    }

    fn is_returned<'b>(&self, sources: &Sources<'b>, call: &'b CallExpression<'b>) -> bool {
        let called = match call.callee.get_inner_expression() {
            Expression::Identifier(name) => name.name.as_str(),
            _ => method(call).map_or("", |(name, _)| name),
        };
        let arguments = || (0..call.arguments.len()).filter_map(|at| argument(call, at));
        let passed = || arguments().any(|each| self.is_length(sources, each));
        match called {
            "Number" | "parseInt" => {
                let read = argument(call, 0);
                passed() || self.header && read.is_some_and(|read| from_header(sources, call.node_id(), read))
            }
            "max" => passed(),
            "min" => passed() && !arguments().any(|each| value(sources, each, 0).is_some_and(|most| most <= SHORT)),
            _ => {
                let local = sources.function_of(&call.callee);
                WIDE_READS.contains(&called) || local.is_some_and(|function| self.returns.contains(&function))
            }
        }
    }

    /// Whether a condition compares a length.
    pub fn is_compared<'b>(&self, sources: &Sources<'b>, test: &'b Expression<'b>) -> bool {
        let is = |side: &'b Expression<'b>| self.is_length(sources, side);
        let compared = |side: &'b Expression<'b>| self.is_compared(sources, side);
        match test.get_inner_expression() {
            Expression::BinaryExpression(compare) => is(&compare.left) || is(&compare.right),
            Expression::UnaryExpression(not) => compared(&not.argument),
            Expression::LogicalExpression(both) => compared(&both.left) || compared(&both.right),
            other => is(other),
        }
    }

    /// A variable that the length of each chunk is added to.
    pub fn is_counter(&self, sources: &Sources, expression: &Expression) -> bool {
        let Some(place) = sources.place(expression) else {
            return false;
        };
        sources.index.assignments.iter().any(|set| match set.operator {
            AssignmentOperator::Addition => {
                let target = sources.target(&set.left);
                let measured = sources.nodes.text(set.right.span());
                target.as_ref() == Some(&place) && (measured.ends_with(".length") || measured.ends_with(".byteLength"))
            }
            _ => false,
        })
    }

    /// Whether what has arrived of a place is compared with a length from the data.
    pub fn awaits<'b>(&self, sources: &Sources<'b>, place: &Place) -> bool {
        sources
            .index
            .comparisons
            .iter()
            .any(|compare| match is_relational(compare) {
                true => {
                    let met = |arrived: &'b Expression<'b>, needed: &'b Expression<'b>| {
                        measures(sources, arrived, place)
                            && !measures(sources, needed, place)
                            && self.is_length(sources, needed)
                    };
                    met(&compare.left, &compare.right) || met(&compare.right, &compare.left)
                }
                _ => false,
            })
    }
}
