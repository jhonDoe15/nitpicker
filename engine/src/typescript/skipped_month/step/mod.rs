use super::place::Place;
use super::start::Dates;
use crate::typescript::failures::calls::view::{View, method, view};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, BindingPattern, CallExpression, Expression, TSType, TSTypeName};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};

const DEPTH: usize = 6;

pub struct Step<'b> {
    pub id: NodeId,
    pub span: Span,
    pub base: &'b Expression<'b>,
    pub utc: bool,
    pub back: bool,
    pub form: Form,
}

pub enum Form {
    Set { month: Span, own_day: Option<Span> },
    Made { day: Span },
}

pub struct Count<'b> {
    month: Option<&'b CallExpression<'b>>,
    terms: Vec<(bool, &'b Expression<'b>)>,
}

pub fn is_date(nodes: &Nodes, callee: &Expression) -> bool {
    matches!(callee.get_inner_expression(), Expression::Identifier(name)
        if name.name == "Date" && nodes.symbol(name).is_none())
}

pub fn is_utc_date(nodes: &Nodes, call: &CallExpression) -> bool {
    method(call).is_some_and(|(object, name)| name == "UTC" && is_date(nodes, object))
}

fn getter<'b>(expression: &'b Expression<'b>, names: [&str; 2]) -> Option<&'b CallExpression<'b>> {
    match view(expression) {
        View::Call(call) if call.arguments.is_empty() => {
            method(call).filter(|(_, name)| names.contains(name)).map(|_| call)
        }
        _ => None,
    }
}

pub fn month_of<'b>(expression: &'b Expression<'b>) -> Option<&'b CallExpression<'b>> {
    getter(expression, ["getMonth", "getUTCMonth"])
}

pub fn day_of<'b>(expression: &'b Expression<'b>) -> Option<&'b CallExpression<'b>> {
    getter(expression, ["getDate", "getUTCDate"])
}

impl<'b> Count<'b> {
    fn of(nodes: &Nodes<'b>, expression: &'b Expression<'b>, depth: usize) -> Count<'b> {
        let mut count = Count {
            month: None,
            terms: Vec::new(),
        };
        count.add(nodes, expression, true, depth);
        count
    }

    fn add(&mut self, nodes: &Nodes<'b>, expression: &'b Expression<'b>, plus: bool, depth: usize) {
        let inner = expression.get_inner_expression();
        if plus
            && self.month.is_none()
            && let Some(call) = month_of(inner)
        {
            self.month = Some(call);
            return;
        }
        match inner {
            Expression::BinaryExpression(sum)
                if matches!(sum.operator, BinaryOperator::Addition | BinaryOperator::Subtraction) =>
            {
                self.add(nodes, &sum.left, plus, depth);
                self.add(
                    nodes,
                    &sum.right,
                    plus == (sum.operator == BinaryOperator::Addition),
                    depth,
                );
            }
            Expression::Identifier(name) if depth < DEPTH && self.month.is_none() && plus => {
                match nodes.initializer(name) {
                    Some(value) if Count::of(nodes, value, depth + 1).month.is_some() => {
                        self.add(nodes, value, plus, depth + 1)
                    }
                    _ => self.terms.push((plus, inner)),
                }
            }
            _ => self.terms.push((plus, inner)),
        }
    }

    fn is_years(&self, nodes: &Nodes<'b>) -> bool {
        self.terms.iter().all(|(_, term)| is_dozens(nodes, term, 0))
    }

    fn goes_back(&self) -> bool {
        self.terms.iter().any(|(plus, term)| !plus || is_negative(term))
    }
}

fn is_negative(term: &Expression) -> bool {
    match term.get_inner_expression() {
        Expression::UnaryExpression(unary) => unary.operator == UnaryOperator::UnaryNegation,
        Expression::BinaryExpression(product) => is_negative(&product.left) || is_negative(&product.right),
        _ => false,
    }
}

fn is_dozens<'b>(nodes: &Nodes<'b>, term: &'b Expression<'b>, depth: usize) -> bool {
    match term.get_inner_expression() {
        Expression::NumericLiteral(number) => number.value % 12.0 == 0.0,
        Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::UnaryNegation => {
            is_dozens(nodes, &unary.argument, depth)
        }
        Expression::BinaryExpression(product) if product.operator == BinaryOperator::Multiplication => {
            is_dozens(nodes, &product.left, depth) || is_dozens(nodes, &product.right, depth)
        }
        Expression::ConditionalExpression(either) => {
            is_dozens(nodes, &either.consequent, depth) && is_dozens(nodes, &either.alternate, depth)
        }
        Expression::Identifier(name) if depth < DEPTH => nodes
            .initializer(name)
            .is_some_and(|value| is_dozens(nodes, value, depth + 1)),
        _ => false,
    }
}

fn day_owner<'b>(nodes: &Nodes<'b>, day: &'b Expression<'b>) -> Option<&'b CallExpression<'b>> {
    day_of(day).or_else(|| match view(day) {
        View::Name(name) => day_of(nodes.initializer(name)?),
        _ => None,
    })
}

fn is_other_type(nodes: &Nodes, base: &Expression) -> bool {
    let View::Name(name) = view(base) else {
        return matches!(view(base), View::This);
    };
    let Some(symbol) = nodes.symbol(name) else { return true };
    let annotation = match nodes.declaration(symbol) {
        AstKind::FormalParameter(parameter) => match &parameter.pattern {
            BindingPattern::BindingIdentifier(_) => parameter.type_annotation.as_deref(),
            _ => None,
        },
        AstKind::VariableDeclarator(variable) => variable.type_annotation.as_deref(),
        _ => None,
    };
    matches!(annotation.map(|found| &found.type_annotation), Some(TSType::TSTypeReference(reference))
        if matches!(&reference.type_name, TSTypeName::IdentifierReference(name) if name.name != "Date"))
}

fn set<'b>(nodes: &Nodes<'b>, id: NodeId, call: &'b CallExpression<'b>) -> Option<Step<'b>> {
    let (base, name) = method(call).filter(|(_, name)| ["setMonth", "setUTCMonth"].contains(name))?;
    let month = call.arguments.first().and_then(Argument::as_expression)?;
    let own_day = match call.arguments.get(1).map(Argument::as_expression) {
        None => None,
        Some(day) => {
            let day = day?;
            let (owner, _) = method(day_owner(nodes, day)?)?;
            (Place::of(nodes, owner).is_some() && Place::of(nodes, owner) == Place::of(nodes, base))
                .then_some(Some(day.span()))?
        }
    };
    let count = Count::of(nodes, month, 0);
    count.month?;
    let fits = call.arguments.len() <= 2 && !count.is_years(nodes) && !is_other_type(nodes, base);
    fits.then(|| Step {
        id,
        span: call.span,
        base,
        utc: name == "setUTCMonth",
        back: count.goes_back(),
        form: Form::Set {
            month: month.span(),
            own_day,
        },
    })
}

fn made<'b>(nodes: &Nodes<'b>, id: NodeId, span: Span, arguments: &'b [Argument<'b>], utc: bool) -> Option<Step<'b>> {
    let day = arguments.get(2).and_then(Argument::as_expression)?;
    let month = arguments.get(1).and_then(Argument::as_expression)?;
    let count = Count::of(nodes, month, 0);
    let (base, _) = method(day_owner(nodes, day)?)?;
    let (read, _) = method(count.month?)?;
    let same = Place::of(nodes, base).is_some_and(|place| Place::of(nodes, read) == Some(place));
    (same && !count.is_years(nodes)).then(|| Step {
        id,
        span,
        base,
        utc,
        back: count.goes_back(),
        form: Form::Made { day: day.span() },
    })
}

impl<'b> Step<'b> {
    pub fn place(&self, dates: &Dates<'_, 'b>) -> Option<Place> {
        match self.form {
            Form::Set { .. } => {
                Place::of(dates.nodes, self.base).filter(|place| place.root.is_some() || !place.path.is_empty())
            }
            Form::Made { .. } => None,
        }
    }
}

pub fn all<'b>(nodes: &Nodes<'b>) -> Vec<Step<'b>> {
    let found = nodes.semantic.nodes().iter().filter_map(|node| match node.kind() {
        AstKind::CallExpression(call) if is_utc_date(nodes, call) => {
            made(nodes, node.id(), call.span, &call.arguments, true)
        }
        AstKind::CallExpression(call) => set(nodes, node.id(), call),
        AstKind::NewExpression(new) if is_date(nodes, &new.callee) => {
            made(nodes, node.id(), new.span, &new.arguments, false)
        }
        _ => None,
    });
    found.collect()
}
