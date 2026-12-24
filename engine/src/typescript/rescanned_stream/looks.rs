//! What is done with the kept text for every chunk, and whether it waits until the chunk can complete a message.
use super::adds::Add;
use super::long::Lengths;
use super::sources::{Sources, argument, method, separator};
use oxc_ast::AstKind;
use oxc_ast::ast::{CallExpression, Expression, Statement};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};

const SEARCHES: [&str; 9] =
    ["indexOf", "lastIndexOf", "includes", "split", "match", "search", "replace", "startsWith", "endsWith"];

pub struct Looks {
    /// The calls that read the whole kept text for every chunk, in the order of the code.
    pub calls: Vec<&'static str>,
    pub separators: Vec<String>,
    /// The chunk is joined only once a separator or enough bytes have arrived.
    pub join_waits: bool,
    /// The kept text is set to something else: the rest, or nothing.
    pub cut: bool,
    pub emptied: bool,
}

struct Found {
    start: u32,
    id: NodeId,
    call: &'static str,
}

fn whole_call<'b>(
    sources: &Sources<'b>,
    add: &Add,
    call: &'b CallExpression<'b>,
) -> Option<(&'static str, Option<String>)> {
    if sources.is_json_parse(call) {
        return sources.is_whole(argument(call, 0)?, &add.place).then_some(("JSON.parse", None));
    }
    let (name, object) = method(call)?;
    if matches!(name, "exec" | "test") {
        let called = if name == "exec" { "exec" } else { "test" };
        return sources.is_whole(argument(call, 0)?, &add.place).then(|| (called, separator(object)));
    }
    let search = SEARCHES.into_iter().find(|each| *each == name)?;
    sources.is_whole(object, &add.place).then(|| (search, argument(call, 0).and_then(separator)))
}

/// `''`, `[]`, `Buffer.alloc(0)` or `new Uint8Array(0)`.
fn is_empty(sources: &Sources, span: Span) -> bool {
    matches!(
        sources.nodes.text(span),
        "''" | "\"\"" | "``" | "Buffer.alloc(0)" | "new Uint8Array(0)" | "Buffer.from('')"
    )
}

impl Looks {
    pub fn of<'b>(sources: &Sources<'b>, lengths: &Lengths, add: &Add) -> Looks {
        let (mut found, mut separators) = (Vec::new(), Vec::new());
        let (mut cut, mut emptied) = (false, false);
        for (id, kind) in sources.nodes.within(add.region) {
            match kind {
                AstKind::CallExpression(call) => {
                    if let Some((name, separator)) = whole_call(sources, add, call) {
                        separators.extend(separator);
                        found.push(Found { start: call.span.start, id, call: name });
                    }
                }
                AstKind::AssignmentExpression(set)
                    if id != add.id && sources.nodes.text(set.left.span()) == add.name =>
                {
                    cut = true;
                    emptied |= is_empty(sources, set.right.span());
                }
                _ => {}
            }
        }
        found.sort_by_key(|each| each.start);
        let waits = Waits { sources, lengths, add, separators: &separators };
        let calls = found.iter().filter(|each| !waits.is_waiting(each.id, true)).map(|each| each.call).collect();
        let join_waits = waits.is_waiting(add.id, false);
        Looks { calls, separators, join_waits, cut, emptied }
    }
}

/// The conditions around a place that keep it from running for every chunk.
struct Waits<'s, 'b> {
    sources: &'s Sources<'b>,
    lengths: &'s Lengths,
    add: &'s Add,
    separators: &'s [String],
}

fn leaves(statement: &Statement) -> bool {
    match statement {
        Statement::ReturnStatement(_) | Statement::ContinueStatement(_) | Statement::BreakStatement(_) => true,
        Statement::BlockStatement(block) => block.body.last().is_some_and(leaves),
        _ => false,
    }
}

impl<'b> Waits<'_, 'b> {
    /// A test of the new chunk for a separator that the kept text is searched for.
    fn tests_chunk(&self, span: Span) -> bool {
        self.sources.nodes.within(span).any(|(_, kind)| match kind {
            AstKind::CallExpression(call) => {
                let Some(("includes" | "indexOf" | "endsWith", object)) = method(call) else { return false };
                let of_chunk = self.sources.chunk(object).is_some_and(|chunk| chunk.symbol == self.add.chunk.symbol);
                of_chunk && argument(call, 0).and_then(separator).is_some_and(|found| self.separators.contains(&found))
            }
            AstKind::IdentifierReference(name) => {
                let made = self.sources.nodes.symbol(name).and_then(|symbol| self.sources.nodes.declarator(symbol));
                let made = made.and_then(|declarator| declarator.init.as_ref()).map(GetSpan::span);
                made.is_some_and(|made| made.end < span.start && self.tests_chunk(made))
            }
            _ => false,
        })
    }

    /// `held < needed`, where `held` counts the bytes that arrived.
    fn counts_bytes(&self, test: &'b Expression<'b>) -> bool {
        let Expression::BinaryExpression(compare) = test.get_inner_expression() else { return false };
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

    /// Whether an `if` around the node, or an earlier one that leaves, holds it back. A search also stops once the
    /// length of the message is remembered.
    fn is_waiting(&self, id: NodeId, search: bool) -> bool {
        let nodes = self.sources.nodes.semantic.nodes();
        let mut inner = nodes.kind(id).span();
        for above in nodes.ancestor_ids(id) {
            let kind = nodes.kind(above);
            let statements = match kind {
                AstKind::IfStatement(branch) if branch.test.span() != inner => {
                    let taken = branch.consequent.span().contains_inclusive(inner);
                    let remembered = search && self.lengths.is_compared(&branch.test);
                    if remembered || taken && self.holds_positive(&branch.test) {
                        return true;
                    }
                    None
                }
                AstKind::BlockStatement(block) => Some(&block.body),
                AstKind::FunctionBody(body) => Some(&body.statements),
                _ => None,
            };
            let earlier = statements.into_iter().flatten().take_while(|statement| statement.span().end <= inner.start);
            for statement in earlier {
                if let Statement::IfStatement(branch) = statement
                    && leaves(&branch.consequent)
                    && (self.tests_chunk(branch.test.span()) || self.counts_bytes(&branch.test))
                {
                    return true;
                }
            }
            inner = kind.span();
            if inner == self.add.region {
                break;
            }
        }
        false
    }
}
