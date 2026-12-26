//! The conditions around a place that keep it from running for every chunk.
use super::adds::Add;
use super::long::Lengths;
use super::sources::{Sources, argument, method, separator};
use oxc_ast::AstKind;
use oxc_ast::ast::{BinaryExpression, Expression, IdentifierReference, Statement};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::{AssignmentOperator, BinaryOperator, UnaryOperator};
use std::collections::HashSet;

pub struct Waits<'s, 'b> {
    pub sources: &'s Sources<'b>,
    pub lengths: &'s Lengths,
    pub add: &'s Add,
    pub separators: &'s [String],
}

fn leaves(statement: &Statement) -> bool {
    match statement {
        Statement::ReturnStatement(_) | Statement::ContinueStatement(_) | Statement::BreakStatement(_) => true,
        Statement::BlockStatement(block) => block.body.last().is_some_and(leaves),
        _ => false,
    }
}

impl<'b> Waits<'_, 'b> {
    fn is_chunk(&self, expression: &'b Expression<'b>) -> bool {
        self.sources
            .chunk(expression)
            .is_some_and(|chunk| chunk.symbol == self.add.chunk.symbol)
    }

    fn is_separator(&self, expression: &Expression) -> bool {
        separator(expression).is_some_and(|found| self.separators.contains(&found))
    }

    /// `chunk[chunk.length - 1]` or `chunk.at(-1)`.
    fn is_part_of_chunk(&self, expression: &'b Expression<'b>) -> bool {
        match expression.get_inner_expression() {
            Expression::ComputedMemberExpression(member) => self.is_chunk(&member.object),
            Expression::CallExpression(call) => {
                method(call).is_some_and(|(name, object)| name == "at" && self.is_chunk(object))
            }
            _ => false,
        }
    }

    fn compares_part(&self, compare: &'b BinaryExpression<'b>) -> bool {
        let met =
            |part: &'b Expression<'b>, sign: &'b Expression<'b>| self.is_part_of_chunk(part) && self.is_separator(sign);
        compare.operator.is_equality() && (met(&compare.left, &compare.right) || met(&compare.right, &compare.left))
    }

    /// A test of the new chunk for a separator that the kept text is searched for.
    fn tests_chunk(&self, span: Span) -> bool {
        self.tests(span, &mut HashSet::new())
    }

    fn tests(&self, span: Span, seen: &mut HashSet<Span>) -> bool {
        seen.insert(span)
            && self.sources.nodes.within(span).any(|(_, kind)| match kind {
                AstKind::CallExpression(call) => match method(call) {
                    Some(("includes" | "indexOf" | "lastIndexOf" | "endsWith" | "split", object)) => {
                        self.is_chunk(object) && argument(call, 0).is_some_and(|sign| self.is_separator(sign))
                    }
                    Some(("test", pattern)) => {
                        self.is_separator(pattern) && argument(call, 0).is_some_and(|text| self.is_chunk(text))
                    }
                    _ => false,
                },
                AstKind::BinaryExpression(compare) => self.compares_part(compare),
                AstKind::IdentifierReference(name) => self.made_by_a_test(name, span, seen),
                _ => false,
            })
    }

    fn made_by_a_test(&self, name: &IdentifierReference, used: Span, seen: &mut HashSet<Span>) -> bool {
        let made = self
            .sources
            .nodes
            .symbol(name)
            .and_then(|symbol| self.sources.nodes.declarator(symbol));
        let made = made.and_then(|declarator| declarator.init.as_ref()).map(GetSpan::span);
        made.is_some_and(|made| made.end < used.start && self.tests(made, seen))
    }

    /// `held < needed`, where `held` counts the bytes that arrived.
    fn counts_bytes(&self, test: &'b Expression<'b>) -> bool {
        let Expression::BinaryExpression(compare) = test.get_inner_expression() else {
            return false;
        };
        let lesser = match compare.operator {
            BinaryOperator::LessThan | BinaryOperator::LessEqualThan => &compare.left,
            BinaryOperator::GreaterThan | BinaryOperator::GreaterEqualThan => &compare.right,
            _ => return false,
        };
        self.lengths.is_counter(self.sources, lesser)
    }

    fn holds_positive(&self, test: &'b Expression<'b>) -> bool {
        let negated = match test.get_inner_expression() {
            Expression::UnaryExpression(not) => not.operator == UnaryOperator::LogicalNot,
            Expression::BinaryExpression(compare) => matches!(
                compare.operator,
                BinaryOperator::Equality | BinaryOperator::StrictEquality | BinaryOperator::LessThan
            ),
            _ => false,
        };
        !negated && self.tests_chunk(test.span())
    }

    /// A branch that stores a length and moves the state that chose it: the header is not looked for again.
    fn remembers_state(&self, branch: Span, state: Span) -> bool {
        let chosen: HashSet<&str> = self
            .sources
            .nodes
            .within(state)
            .map(|(_, kind)| self.sources.nodes.text(kind.span()))
            .collect();
        let sets = || {
            self.sources
                .index
                .assignments
                .iter()
                .filter(move |set| branch.contains_inclusive(set.span))
        };
        sets().any(|set| chosen.contains(self.sources.nodes.text(set.left.span())))
            && sets().any(|set| {
                set.operator == AssignmentOperator::Assign && self.lengths.is_length(self.sources, &set.right)
            })
    }

    /// Whether an `if` around the node, or an earlier one that leaves, holds it back. A search also stops once the
    /// length of the message is remembered.
    pub fn is_waiting(&self, id: NodeId, region: Span, search: bool) -> bool {
        let nodes = self.sources.nodes.semantic.nodes();
        let mut inner = nodes.kind(id).span();
        for above in nodes.ancestor_ids(id) {
            let kind = nodes.kind(above);
            let statements = match kind {
                AstKind::IfStatement(branch) if branch.test.span() != inner => {
                    let taken = branch.consequent.span().contains_inclusive(inner);
                    let remembered = search
                        && (self.lengths.is_compared(self.sources, &branch.test)
                            || self.remembers_state(inner, branch.test.span()));
                    if remembered || taken && self.holds_positive(&branch.test) {
                        return true;
                    }
                    None
                }
                AstKind::SwitchCase(case) => {
                    let AstKind::SwitchStatement(switch) = nodes.parent_kind(above) else {
                        return false;
                    };
                    if search && self.remembers_state(case.span, switch.discriminant.span()) {
                        return true;
                    }
                    None
                }
                AstKind::BlockStatement(block) => Some(&block.body),
                AstKind::FunctionBody(body) => Some(&body.statements),
                _ => None,
            };
            let earlier = statements
                .into_iter()
                .flatten()
                .take_while(|statement| statement.span().end <= inner.start);
            for statement in earlier {
                if let Statement::IfStatement(branch) = statement
                    && leaves(&branch.consequent)
                    && (self.tests_chunk(branch.test.span()) || self.counts_bytes(&branch.test))
                {
                    return true;
                }
            }
            inner = kind.span();
            if inner == region {
                break;
            }
        }
        false
    }
}
