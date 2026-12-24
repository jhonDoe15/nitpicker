//! Lengths that come from the data: fields of 32 bits or more and `Content-Length`, followed by name to where they are
//! compared with what has arrived.
use super::super::sources::{Place, Sources, argument, method};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, BinaryExpression, Expression, ObjectPropertyKind, PropertyKey};
use oxc_span::GetSpan;
use oxc_syntax::operator::{AssignmentOperator, BinaryOperator};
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
const PASSES: usize = 4;

pub struct Lengths {
    /// Names of variables and members that hold such a length.
    names: HashSet<String>,
    header: bool,
}

fn is_measure(name: &str) -> bool {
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

/// The place whose `length` an expression takes, anywhere in it.
pub fn measures(sources: &Sources, expression: &Expression, place: &Place) -> bool {
    sources.nodes.within(expression.span()).any(|(_, kind)| match kind {
        AstKind::StaticMemberExpression(member) => {
            matches!(member.property.name.as_str(), "length" | "byteLength")
                && sources.place(&member.object).as_ref() == Some(place)
        }
        _ => false,
    })
}

impl Lengths {
    pub fn of(nodes: &Nodes, text: &str) -> Lengths {
        let header = text.to_ascii_lowercase().contains("content-length");
        let mut lengths = Lengths { names: HashSet::new(), header };
        for _ in 0..PASSES {
            let kinds = || nodes.semantic.nodes().iter().map(|node| node.kind());
            let mut found: Vec<String> = kinds().filter_map(|kind| lengths.set_by(kind)).collect();
            found.extend(kinds().filter_map(|kind| lengths.member_set_by(nodes, kind)));
            let before = lengths.names.len();
            lengths.names.extend(found);
            if before == lengths.names.len() {
                break;
            }
        }
        lengths
    }

    /// The name that a node sets to a length.
    fn set_by(&self, kind: AstKind) -> Option<String> {
        let (name, value) = match kind {
            AstKind::VariableDeclarator(declarator) => {
                (declarator.id.get_binding_identifier()?.name.to_string(), declarator.init.as_ref()?)
            }
            AstKind::AssignmentExpression(set) if set.operator == AssignmentOperator::Assign => {
                let name = match &set.left {
                    AssignmentTarget::AssignmentTargetIdentifier(name) => name.name.to_string(),
                    AssignmentTarget::StaticMemberExpression(member) => member.property.name.to_string(),
                    _ => return None,
                };
                (name, &set.right)
            }
            AstKind::ObjectProperty(property) => match &property.key {
                PropertyKey::StaticIdentifier(key) if !is_measure(&key.name) => (key.name.to_string(), &property.value),
                _ => return None,
            },
            _ => return None,
        };
        self.is_length(value).then_some(name)
    }

    /// `state.length`, where `state` is set to an object whose `length` is a length from the data.
    fn member_set_by(&self, nodes: &Nodes, kind: AstKind) -> Option<String> {
        let (target, value) = match kind {
            AstKind::VariableDeclarator(declarator) => (declarator.id.span(), declarator.init.as_ref()?),
            AstKind::AssignmentExpression(set) => (set.left.span(), &set.right),
            _ => return None,
        };
        let Expression::ObjectExpression(object) = value.get_inner_expression() else { return None };
        object.properties.iter().find_map(|property| {
            let ObjectPropertyKind::ObjectProperty(property) = property else { return None };
            let PropertyKey::StaticIdentifier(key) = &property.key else { return None };
            (is_measure(&key.name) && self.is_length(&property.value))
                .then(|| format!("{}.{}", nodes.text(target), key.name))
        })
    }

    /// Arithmetic on a length that was read from the data.
    pub fn is_length(&self, value: &Expression) -> bool {
        match value.get_inner_expression() {
            Expression::Identifier(name) => self.names.contains(name.name.as_str()),
            Expression::StaticMemberExpression(member) => {
                let property = member.property.name.as_str();
                match is_measure(property) {
                    true => self.names.iter().any(|name| {
                        name.strip_suffix(property).and_then(|owner| owner.strip_suffix('.')).is_some_and(|owner| {
                            matches!(&member.object, Expression::Identifier(found) if found.name == owner)
                                || matches!(&member.object, Expression::StaticMemberExpression(found)
                                    if owner.ends_with(found.property.name.as_str()) && owner.starts_with("this."))
                        })
                    }),
                    false => self.names.contains(property),
                }
            }
            Expression::BinaryExpression(sum) => {
                !is_relational(sum) && (self.is_length(&sum.left) || self.is_length(&sum.right))
            }
            Expression::LogicalExpression(either) => self.is_length(&either.left) || self.is_length(&either.right),
            Expression::ConditionalExpression(either) => {
                self.is_length(&either.consequent) || self.is_length(&either.alternate)
            }
            Expression::CallExpression(call) => {
                let called = match call.callee.get_inner_expression() {
                    Expression::Identifier(name) => name.name.as_str(),
                    _ => method(call).map_or("", |(name, _)| name),
                };
                let parsed = self.header && matches!(called, "Number" | "parseInt");
                let passed = matches!(called, "Number" | "max" | "min")
                    && (0..call.arguments.len()).any(|at| argument(call, at).is_some_and(|each| self.is_length(each)));
                WIDE_READS.contains(&called) || parsed || passed
            }
            _ => false,
        }
    }

    /// Whether a condition compares a length.
    pub fn is_compared(&self, test: &Expression) -> bool {
        match test.get_inner_expression() {
            Expression::BinaryExpression(compare) => self.is_length(&compare.left) || self.is_length(&compare.right),
            Expression::UnaryExpression(not) => self.is_compared(&not.argument),
            Expression::LogicalExpression(both) => self.is_compared(&both.left) || self.is_compared(&both.right),
            other => self.is_length(other),
        }
    }

    /// A variable that the length of each chunk is added to.
    pub fn is_counter(&self, sources: &Sources, expression: &Expression) -> bool {
        let Some(place) = sources.place(expression) else { return false };
        sources.index.assignments.iter().any(|set| match set.operator {
            AssignmentOperator::Addition => {
                let target = match &set.left {
                    AssignmentTarget::AssignmentTargetIdentifier(name) => sources.named(name),
                    AssignmentTarget::StaticMemberExpression(member) => sources.member(member),
                    _ => None,
                };
                let measured = sources.nodes.text(set.right.span());
                target.as_ref() == Some(&place) && (measured.ends_with(".length") || measured.ends_with(".byteLength"))
            }
            _ => false,
        })
    }

    /// Whether what has arrived of a place is compared with a length from the data.
    pub fn awaits(&self, sources: &Sources, place: &Place) -> bool {
        sources.index.comparisons.iter().any(|compare| match is_relational(compare) {
            true => {
                let met = |arrived: &Expression, needed: &Expression| {
                    measures(sources, arrived, place) && !measures(sources, needed, place) && self.is_length(needed)
                };
                met(&compare.left, &compare.right) || met(&compare.right, &compare.left)
            }
            _ => false,
        })
    }
}
