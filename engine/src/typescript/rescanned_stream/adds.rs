//! The places that add a chunk to text or bytes which live longer than the chunk.
use super::sources::{Chunk, Place, Sources};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, AssignmentExpression, BindingPattern, CallExpression, Expression, NewExpression};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::{AssignmentOperator, BinaryOperator};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Join {
    Text,
    Call(&'static str),
    Copy,
}

pub struct Add {
    pub at: u32,
    pub id: NodeId,
    pub place: Place,
    pub name: String,
    pub join: Join,
    pub chunk: Chunk,
    /// What runs once for every chunk: the body of the loop that reads them, or of the function that is handed one.
    pub region: Span,
}

type Added<'b> = (Join, Vec<&'b Expression<'b>>);

fn parts<'b>(call: &'b CallExpression<'b>) -> Vec<&'b Expression<'b>> {
    match call
        .arguments
        .first()
        .and_then(Argument::as_expression)
        .map(Expression::get_inner_expression)
    {
        Some(Expression::ArrayExpression(list)) => list
            .elements
            .iter()
            .filter_map(|element| match element {
                oxc_ast::ast::ArrayExpressionElement::SpreadElement(spread) => Some(&spread.argument),
                other => other.as_expression(),
            })
            .collect(),
        _ => call.arguments.iter().filter_map(Argument::as_expression).collect(),
    }
}

fn joined<'b>(value: &'b Expression<'b>) -> Option<Added<'b>> {
    match value.get_inner_expression() {
        Expression::BinaryExpression(sum) if sum.operator == BinaryOperator::Addition => {
            Some((Join::Text, vec![&sum.left, &sum.right]))
        }
        Expression::NewExpression(made) => spread(made).map(|parts| (Join::Copy, parts)),
        Expression::TemplateLiteral(template) => Some((Join::Text, template.expressions.iter().collect())),
        Expression::CallExpression(call) => match call.callee.get_inner_expression() {
            Expression::Identifier(name) if name.name == "concat" => Some((Join::Call("concat"), parts(call))),
            Expression::StaticMemberExpression(member) if member.property.name == "concat" => {
                let owner = matches!(&member.object, Expression::Identifier(name) if name.name == "Buffer");
                owner.then(|| (Join::Call("Buffer.concat"), parts(call)))
            }
            _ => None,
        },
        _ => None,
    }
}

/// `new Uint8Array([...kept, ...chunk])`.
fn spread<'b>(made: &'b NewExpression<'b>) -> Option<Vec<&'b Expression<'b>>> {
    let Some(Expression::ArrayExpression(list)) = made.arguments.first().and_then(Argument::as_expression) else {
        return None;
    };
    let parts = list.elements.iter().map(|element| match element {
        oxc_ast::ast::ArrayExpressionElement::SpreadElement(spread) => Some(&spread.argument),
        _ => None,
    });
    parts.collect()
}

/// `new Uint8Array(kept.length + chunk.length)`, by the two whose lengths make up the size.
fn sized<'b>(made: &'b NewExpression<'b>) -> Option<[&'b Expression<'b>; 2]> {
    let size = made.arguments.first().and_then(Argument::as_expression)?;
    let Expression::BinaryExpression(sum) = size.get_inner_expression() else {
        return None;
    };
    let measured = |side: &'b Expression<'b>| match side.get_inner_expression() {
        Expression::StaticMemberExpression(member)
            if matches!(member.property.name.as_str(), "length" | "byteLength") =>
        {
            Some(&member.object)
        }
        _ => None,
    };
    (sum.operator == BinaryOperator::Addition).then_some(())?;
    Some([measured(&sum.left)?, measured(&sum.right)?])
}

/// `kept = joined`, where `joined` was joined from both or made to the size of both.
fn copied<'b>(sources: &Sources<'b>, value: &'b Expression<'b>) -> Option<Added<'b>> {
    let Expression::Identifier(name) = value.get_inner_expression() else {
        return None;
    };
    let declarator = sources.nodes.declarator(sources.nodes.symbol(name)?)?;
    matches!(declarator.id, BindingPattern::BindingIdentifier(_)).then_some(())?;
    match declarator.init.as_ref()? {
        Expression::NewExpression(made) => Some((Join::Copy, sized(made)?.to_vec())),
        made @ Expression::CallExpression(_) => joined(made),
        _ => None,
    }
}

fn added<'b>(sources: &Sources<'b>, assignment: &'b AssignmentExpression<'b>, place: &Place) -> Option<Added<'b>> {
    match assignment.operator {
        AssignmentOperator::Addition => Some((Join::Text, vec![&assignment.right])),
        AssignmentOperator::Assign => {
            let (join, parts) = joined(&assignment.right).or_else(|| copied(sources, &assignment.right))?;
            let kept = parts
                .iter()
                .position(|part| sources.place(part).as_ref() == Some(place))?;
            let others = parts
                .iter()
                .enumerate()
                .filter(|(at, _)| *at != kept)
                .map(|(_, part)| *part)
                .collect();
            Some((join, others))
        }
        _ => None,
    }
}

pub fn all<'b>(sources: &Sources<'b>) -> Vec<Add> {
    let found = sources.nodes.semantic.nodes().iter().filter_map(|node| {
        let AstKind::AssignmentExpression(assignment) = node.kind() else {
            return None;
        };
        let place = sources.target(&assignment.left)?;
        let (join, others) = added(sources, assignment, &place)?;
        let chunk = others.iter().find_map(|part| sources.chunk(part))?;
        let region = sources.region(node.id())?;
        if place
            .symbol
            .is_some_and(|symbol| !sources.outlives(symbol, region, place.path.is_empty()))
        {
            return None;
        }
        let name = sources.nodes.text(assignment.left.span()).to_string();
        Some(Add {
            at: assignment.span.start,
            id: node.id(),
            place,
            name,
            join,
            chunk,
            region,
        })
    });
    found.collect()
}
