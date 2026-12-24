//! What an expression holds of the list item a row was rendered for, and what else it depends on.
use oxc_ast::ast::{Argument, ArrayExpressionElement, Expression, ObjectPropertyKind};
use oxc_ast::ast::{ChainElement, LogicalOperator, PropertyKey};
use std::collections::HashMap;

/// `item` is the path to the item data the value contains; `tests` are the paths a condition in it was worked out
/// from; `other` says it also depends on something a row does not get from the list, such as state; `data` says it is
/// the answer of a query.
#[derive(Clone, Default, Debug)]
pub struct Value {
    pub item: Option<String>,
    pub tests: Vec<String>,
    pub other: bool,
    pub data: bool,
}

impl Value {
    pub fn other() -> Value {
        Value { other: true, ..Value::default() }
    }

    pub fn data() -> Value {
        Value { data: true, ..Value::default() }
    }

    pub fn item(path: &str) -> Value {
        Value { item: Some(path.to_string()), ..Value::default() }
    }

    pub fn with(mut self, more: Value) -> Value {
        self.tests.extend(more.tests);
        self.item = self.item.or(more.item);
        self.other = self.other || more.other;
        self.data = self.data || more.data;
        self
    }

    fn verdict(mut self) -> Value {
        self.tests.extend(self.item.take());
        self
    }
}

#[derive(Clone)]
pub enum Bound {
    One(Value),
    Record(HashMap<String, Value>, Value),
}

impl Bound {
    pub fn value(&self) -> Value {
        match self {
            Bound::One(value) => value.clone(),
            Bound::Record(fields, rest) => {
                let mut names: Vec<&String> = fields.keys().collect();
                names.sort();
                names.into_iter().fold(rest.clone(), |all, name| all.with(fields[name].clone()))
            }
        }
    }

    pub fn member(&self, name: &str) -> Value {
        match self {
            Bound::Record(fields, rest) => fields.get(name).cloned().unwrap_or_else(|| rest.clone()),
            Bound::One(value) => member_of(value.clone(), name),
        }
    }
}

fn member_of(mut value: Value, name: &str) -> Value {
    if let Some(path) = &mut value.item {
        path.push('.');
        path.push_str(name);
    }
    value
}

/// Names bound in a function; a name not bound here belongs to the module or the platform and never changes by row.
pub type Env = HashMap<String, Bound>;

fn all<'b, 'a: 'b>(env: &Env, expressions: impl Iterator<Item = &'b Expression<'a>>) -> Value {
    expressions.fold(Value::default(), |found, each| found.with(eval(env, each)))
}

fn argument<'b, 'a>(argument: &'b Argument<'a>) -> Option<&'b Expression<'a>> {
    match argument {
        Argument::SpreadElement(spread) => Some(&spread.argument),
        other => other.as_expression(),
    }
}

fn arguments(env: &Env, list: &[Argument]) -> Value {
    all(env, list.iter().filter_map(argument))
}

pub fn is_hook_name(name: &str) -> bool {
    name.strip_prefix("use").and_then(|rest| rest.chars().next()).is_some_and(|first| first.is_ascii_uppercase())
}

fn call(env: &Env, callee: &Expression, list: &[Argument]) -> Value {
    match callee.get_inner_expression() {
        Expression::Identifier(name) if is_hook_name(&name.name) => Value::other(),
        Expression::Identifier(name) if name.name == "Boolean" => arguments(env, list).verdict(),
        Expression::Identifier(name) => {
            let called = env.get(name.name.as_str()).map(Bound::value).unwrap_or_default();
            called.with(arguments(env, list))
        }
        Expression::StaticMemberExpression(member) => {
            let receiver = eval(env, &member.object);
            if receiver.other && receiver.item.is_none() {
                return Value::other();
            }
            receiver.with(arguments(env, list))
        }
        other => eval(env, other).with(arguments(env, list)),
    }
}

fn object(env: &Env, properties: &[ObjectPropertyKind]) -> Value {
    all(
        env,
        properties.iter().map(|property| match property {
            ObjectPropertyKind::ObjectProperty(property) => &property.value,
            ObjectPropertyKind::SpreadProperty(spread) => &spread.argument,
        }),
    )
}

fn array<'b, 'a>(element: &'b ArrayExpressionElement<'a>) -> Option<&'b Expression<'a>> {
    match element {
        ArrayExpressionElement::SpreadElement(spread) => Some(&spread.argument),
        other => other.as_expression(),
    }
}

fn identifier(env: &Env, name: &str) -> Value {
    env.get(name).map(Bound::value).unwrap_or_default()
}

/// The value with the fields of an object literal kept apart, so that each keeps its own path.
pub fn bound(env: &Env, expression: &Expression) -> Bound {
    let found = match expression.get_inner_expression() {
        Expression::Identifier(name) if env.contains_key(name.name.as_str()) => return env[name.name.as_str()].clone(),
        Expression::ObjectExpression(found) => found,
        other => return Bound::One(eval(env, other)),
    };
    let mut fields = HashMap::new();
    let mut rest = Value::default();
    for property in &found.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => match property.key.static_name() {
                Some(_) => {
                    let name = key_name(&property.key).unwrap_or_default().to_string();
                    fields.insert(name, eval(env, &property.value));
                }
                None => rest = rest.with(eval(env, &property.value)),
            },
            ObjectPropertyKind::SpreadProperty(spread) => rest = rest.with(eval(env, &spread.argument)),
        }
    }
    Bound::Record(fields, rest)
}

pub fn key_name<'b>(key: &'b PropertyKey) -> Option<&'b str> {
    match key {
        PropertyKey::StaticIdentifier(name) => Some(name.name.as_str()),
        _ => None,
    }
}

pub fn eval(env: &Env, expression: &Expression) -> Value {
    match expression.get_inner_expression() {
        Expression::Identifier(name) => identifier(env, &name.name),
        Expression::StaticMemberExpression(member) => match member.object.get_inner_expression() {
            Expression::Identifier(name) if env.contains_key(name.name.as_str()) => {
                env[name.name.as_str()].member(&member.property.name)
            }
            object => member_of(eval(env, object), &member.property.name),
        },
        Expression::ComputedMemberExpression(member) => {
            eval(env, &member.object).with(eval(env, &member.expression))
        }
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::CallExpression(found) => call(env, &found.callee, &found.arguments),
            ChainElement::StaticMemberExpression(member) => {
                member_of(eval(env, &member.object), &member.property.name)
            }
            ChainElement::ComputedMemberExpression(member) => {
                eval(env, &member.object).with(eval(env, &member.expression))
            }
            _ => Value::other(),
        },
        Expression::CallExpression(found) => call(env, &found.callee, &found.arguments),
        Expression::NewExpression(found) => arguments(env, &found.arguments),
        Expression::TemplateLiteral(template) => all(env, template.expressions.iter()),
        Expression::TaggedTemplateExpression(tagged) => all(env, tagged.quasi.expressions.iter()),
        Expression::BinaryExpression(binary) => {
            let both = eval(env, &binary.left).with(eval(env, &binary.right));
            let compares = binary.operator.is_equality() || binary.operator.is_compare();
            if compares || binary.operator.is_relational() { both.verdict() } else { both }
        }
        Expression::UnaryExpression(unary) => eval(env, &unary.argument).verdict(),
        Expression::LogicalExpression(logical) => {
            let left = eval(env, &logical.left);
            let gate = logical.operator == LogicalOperator::And && left.other && left.item.is_none();
            if gate { left } else { left.with(eval(env, &logical.right)) }
        }
        Expression::ConditionalExpression(choice) => {
            let test = eval(env, &choice.test);
            if test.other {
                return Value::other();
            }
            eval(env, &choice.consequent).with(eval(env, &choice.alternate))
        }
        Expression::ObjectExpression(found) => object(env, &found.properties),
        Expression::ArrayExpression(found) => all(env, found.elements.iter().filter_map(array)),
        Expression::SequenceExpression(sequence) => {
            sequence.expressions.last().map(|last| eval(env, last)).unwrap_or_default()
        }
        Expression::AwaitExpression(awaited) => eval(env, &awaited.argument),
        _ => Value::default(),
    }
}
