use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::Statement;
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

struct Fork {
    common: NodeId,
    left: Option<NodeId>,
    right: Option<NodeId>,
}

fn fork(nodes: &Nodes, a: NodeId, b: NodeId) -> Option<Fork> {
    let up = |id: NodeId| std::iter::once(id).chain(nodes.semantic.nodes().ancestor_ids(id));
    let (left, right): (Vec<NodeId>, Vec<NodeId>) = (up(a).collect(), up(b).collect());
    let shared = left
        .iter()
        .rev()
        .zip(right.iter().rev())
        .take_while(|(one, other)| one == other)
        .count();
    let common = *left.get(left.len().checked_sub(shared)?)?;
    let below = |path: &[NodeId]| path.len().checked_sub(shared + 1).and_then(|at| path.get(at)).copied();
    Some(Fork {
        common,
        left: below(&left),
        right: below(&right),
    })
}

fn leaves(statement: Option<&Statement>) -> bool {
    match statement {
        Some(
            Statement::ReturnStatement(_)
            | Statement::ThrowStatement(_)
            | Statement::BreakStatement(_)
            | Statement::ContinueStatement(_),
        ) => true,
        Some(Statement::BlockStatement(block)) => leaves(block.body.last()),
        _ => false,
    }
}

fn is_left_before(nodes: &Nodes, from: NodeId, to: NodeId) -> bool {
    let end = nodes.semantic.nodes().kind(to).span();
    nodes.semantic.nodes().ancestors(from).any(|above| match above.kind() {
        AstKind::BlockStatement(block) => !block.span.contains_inclusive(end) && leaves(block.body.last()),
        _ => false,
    })
}

pub fn apart(nodes: &Nodes, a: NodeId, b: NodeId) -> bool {
    let start = |id: NodeId| nodes.semantic.nodes().kind(id).span().start;
    let (first, second) = if start(a) <= start(b) { (a, b) } else { (b, a) };
    let Some(fork) = fork(nodes, first, second) else {
        return false;
    };
    let (Some(left), Some(right)) = (fork.left, fork.right) else {
        return false;
    };
    let span = |id: NodeId| nodes.semantic.nodes().kind(id).span();
    let is_split = match nodes.semantic.nodes().kind(fork.common) {
        AstKind::IfStatement(branch) => {
            let test = branch.test.span();
            !test.contains_inclusive(span(left)) && !test.contains_inclusive(span(right))
        }
        AstKind::ConditionalExpression(branch) => {
            let test = branch.test.span();
            !test.contains_inclusive(span(left)) && !test.contains_inclusive(span(right))
        }
        AstKind::SwitchStatement(_) => match nodes.semantic.nodes().kind(left) {
            AstKind::SwitchCase(case) => leaves(case.consequent.last()),
            _ => false,
        },
        _ => false,
    };
    is_split || is_left_before(nodes, first, second)
}

pub fn is_optional(nodes: &Nodes, first: NodeId, second: NodeId) -> bool {
    let Some(fork) = fork(nodes, first, second) else {
        return true;
    };
    let inside = nodes.semantic.nodes().kind(second).span();
    let within = |region: Span| region.contains_inclusive(inside);
    nodes
        .semantic
        .nodes()
        .ancestor_ids(second)
        .take_while(|id| *id != fork.common)
        .any(|id| match nodes.semantic.nodes().kind(id) {
            AstKind::IfStatement(branch) => !within(branch.test.span()),
            AstKind::ConditionalExpression(branch) => !within(branch.test.span()),
            AstKind::LogicalExpression(both) => within(both.right.span()),
            AstKind::SwitchCase(_)
            | AstKind::WhileStatement(_)
            | AstKind::ForStatement(_)
            | AstKind::ForOfStatement(_)
            | AstKind::ForInStatement(_)
            | AstKind::CatchClause(_)
            | AstKind::Function(_)
            | AstKind::ArrowFunctionExpression(_) => true,
            _ => false,
        })
}

pub fn repeats(nodes: &Nodes, id: NodeId, outside: Option<Span>) -> Option<Span> {
    let function = nodes.function(id);
    nodes
        .semantic
        .nodes()
        .ancestor_ids(id)
        .take_while(|above| Some(*above) != function)
        .find_map(|above| {
            let (span, body) = match nodes.semantic.nodes().kind(above) {
                AstKind::WhileStatement(found) => (found.span, found.body.span()),
                AstKind::DoWhileStatement(found) => (found.span, found.body.span()),
                AstKind::ForStatement(found) => (found.span, found.body.span()),
                AstKind::ForOfStatement(found) => (found.span, found.body.span()),
                AstKind::ForInStatement(found) => (found.span, found.body.span()),
                _ => return None,
            };
            outside
                .is_none_or(|declared| !body.contains_inclusive(declared))
                .then_some(span)
        })
}
