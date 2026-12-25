//! The keys that the optional spreads of an object set, and which two values are halves of one condition.
use super::terms::{Kind, Term};
use crate::typescript::overwritten::inputs::{Inputs, Part};
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, LogicalOperator, ObjectExpression, ObjectPropertyKind, PropertyKey, UnaryOperator};
use oxc_span::{GetSpan, Span};

const LISTS: [&str; 5] = ["AND", "OR", "$and", "$or", "$nor"];
const SIDES: [&[&str]; 4] = [
    &["gt", "gte", "min", "from", "after", "start", "since"],
    &["lt", "lte", "max", "to", "before", "end", "until"],
    &["in"],
    &["not", "notIn", "ne", "nin"],
];
const CONSTANTS: usize = 3;

pub enum Half {
    /// An object with one operator: its side, its name, and how it is written.
    Operator {
        side: usize,
        name: String,
        written: String,
    },
    List,
    Unknown,
}

pub struct Setter<'b> {
    pub key: &'b str,
    pub written_key: &'b str,
    /// Where the key starts.
    pub at: u32,
    /// The position of the spread among the properties of the object.
    pub spread: usize,
    pub value: Span,
    pub half: Half,
    pub terms: std::rc::Rc<Vec<Term>>,
    pub conditions: std::rc::Rc<Vec<(&'b Expression<'b>, bool)>>,
}

impl Setter<'_> {
    pub fn asks(&self, input: &[Part]) -> bool {
        self.terms
            .iter()
            .any(|term| matches!(&term.kind, Kind::Has(path) if path == input))
    }
}

pub struct Entry<'b> {
    pub at: usize,
    /// The key of a property that is always there.
    pub plain: Option<&'b str>,
    pub setters: Vec<Setter<'b>>,
}

pub fn two_parts(first: &Setter, second: &Setter) -> bool {
    match (&first.half, &second.half) {
        (Half::Operator { side: a, .. }, Half::Operator { side: b, .. }) => a != b,
        (Half::List, Half::List) => LISTS.contains(&first.key),
        _ => false,
    }
}

type Optional<'b> = (Vec<(&'b Expression<'b>, bool)>, &'b ObjectExpression<'b>);

fn nothing(expression: &Expression) -> bool {
    match expression.get_inner_expression() {
        Expression::ObjectExpression(object) => object.properties.is_empty(),
        Expression::Identifier(identifier) => identifier.name == "undefined",
        Expression::NullLiteral(_) => true,
        Expression::BooleanLiteral(boolean) => !boolean.value,
        Expression::UnaryExpression(unary) => unary.operator == UnaryOperator::Void,
        _ => false,
    }
}

impl<'b> Inputs<'_, 'b> {
    /// The object that a spread adds under its conditions.
    fn optional(&self, expression: &'b Expression<'b>, left: usize) -> Option<Optional<'b>> {
        match expression.get_inner_expression() {
            Expression::LogicalExpression(logical) if logical.operator == LogicalOperator::And => {
                self.under((&logical.left, true), &logical.right, left)
            }
            Expression::LogicalExpression(logical) if nothing(&logical.right) => self.optional(&logical.left, left),
            Expression::ConditionalExpression(choice) if nothing(&choice.alternate) => {
                self.under((&choice.test, true), &choice.consequent, left)
            }
            Expression::ConditionalExpression(choice) if nothing(&choice.consequent) => {
                self.under((&choice.test, false), &choice.alternate, left)
            }
            Expression::Identifier(identifier) if left > 0 => {
                let init = self.nodes.initializer(identifier)?;
                let symbol = self.nodes.symbol(identifier)?;
                let only_spread = self
                    .nodes
                    .uses(symbol)
                    .all(|id| matches!(self.nodes.above(id).1, AstKind::SpreadElement(_)));
                only_spread.then(|| self.optional(init, left - 1))?
            }
            _ => None,
        }
    }

    fn under(
        &self,
        condition: (&'b Expression<'b>, bool),
        value: &'b Expression<'b>,
        left: usize,
    ) -> Option<Optional<'b>> {
        if let Expression::ObjectExpression(object) = value.get_inner_expression() {
            return Some((vec![condition], object));
        }
        let (mut conditions, object) = self.optional(value, left)?;
        conditions.insert(0, condition);
        Some((conditions, object))
    }

    fn half(&self, value: &'b Expression<'b>) -> Half {
        match value.get_inner_expression() {
            Expression::ArrayExpression(_) => Half::List,
            Expression::ObjectExpression(object) if object.properties.len() == 1 => {
                let ObjectPropertyKind::ObjectProperty(operator) = &object.properties[0] else {
                    return Half::Unknown;
                };
                let name = match &operator.key {
                    PropertyKey::StaticMemberExpression(member) if operator.computed => {
                        Some(member.property.name.to_string())
                    }
                    key if !operator.computed => key.static_name().and_then(|name| name.as_str().map(str::to_string)),
                    _ => None,
                };
                let Some(name) = name else {
                    return Half::Unknown;
                };
                let bare = name.strip_prefix('$').unwrap_or(&name);
                let Some(side) = SIDES.iter().position(|side| side.contains(&bare)) else {
                    return Half::Unknown;
                };
                let written = self.nodes.text(operator.span).to_string();
                Half::Operator { side, name, written }
            }
            _ => Half::Unknown,
        }
    }

    fn setters(&self, at: usize, argument: &'b Expression<'b>) -> Vec<Setter<'b>> {
        let Some((conditions, object)) = self.optional(argument, CONSTANTS) else {
            return Vec::new();
        };
        let mut terms = Vec::new();
        for (condition, positive) in &conditions {
            self.terms(condition, *positive, &mut terms);
        }
        let (terms, conditions) = (std::rc::Rc::new(terms), std::rc::Rc::new(conditions));
        let mut setters = Vec::new();
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                setters.clear();
                continue;
            };
            let Some(key) = self.key(&property.key, property.computed) else {
                continue;
            };
            setters.push(Setter {
                key,
                written_key: self.nodes.text(property.key.span()),
                at: property.key.span().start,
                spread: at,
                value: property.value.span(),
                half: self.half(&property.value),
                terms: terms.clone(),
                conditions: conditions.clone(),
            });
        }
        setters
    }

    fn key(&self, key: &PropertyKey<'b>, computed: bool) -> Option<&'b str> {
        if computed {
            return None;
        }
        Some(self.nodes.text(key.span()).trim_matches(['\'', '"']))
    }
}

pub fn entries<'b>(inputs: &Inputs<'_, 'b>, object: &'b ObjectExpression<'b>) -> Vec<Entry<'b>> {
    let entries = object
        .properties
        .iter()
        .enumerate()
        .map(|(at, property)| match property {
            ObjectPropertyKind::SpreadProperty(spread) => Entry {
                at,
                plain: None,
                setters: inputs.setters(at, &spread.argument),
            },
            ObjectPropertyKind::ObjectProperty(property) => Entry {
                at,
                plain: inputs.key(&property.key, property.computed),
                setters: Vec::new(),
            },
        });
    entries.collect()
}
