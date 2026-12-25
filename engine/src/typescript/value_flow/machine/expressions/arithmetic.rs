use super::scaled;
use crate::typescript::value_flow::machine::builtins::union;
use crate::typescript::value_flow::machine::{Machine, Rules};
use crate::typescript::value_flow::{Shape, Value};

pub(in crate::typescript::value_flow::machine) const FLOOR: u8 = 1;
pub(in crate::typescript::value_flow::machine) const CAP: u8 = 2;

pub(in crate::typescript::value_flow::machine) fn bounded<'a>(side: u8, arguments: &[Value<'a>]) -> Value<'a> {
    let server = |value: &Value<'a>| value.stored && value.reaching().is_empty();
    if arguments.iter().any(server) {
        return Value::server();
    }
    let constant = arguments
        .iter()
        .any(|value| matches!(value.shape, Shape::Literal(_)) && value.reaching().is_empty());
    let kept = arguments.iter().fold(0, |bounds, value| bounds | value.bounds);
    let bounds = if constant { kept | side } else { kept };
    if bounds == FLOOR | CAP {
        return Value::server();
    }
    Value {
        bounds,
        ..union(arguments)
    }
}

const SUMS: [&str; 3] = ["plus", "minus", "sub"];
const PRODUCTS: [&str; 5] = ["times", "mul", "multipliedBy", "div", "dividedBy"];
const ORDERINGS: [&str; 8] = [
    "gt",
    "gte",
    "lt",
    "lte",
    "greaterThan",
    "greaterThanOrEqualTo",
    "lessThan",
    "lessThanOrEqualTo",
];

impl<'a, R: Rules<'a>> Machine<'_, 'a, R> {
    pub(in crate::typescript::value_flow::machine) fn overwrite(&mut self, arguments: &[Value<'a>]) {
        let Some((target, sources)) = arguments.split_first() else {
            return;
        };
        let (Shape::Caller, Some(origin)) = (&target.shape, target.origins.first()) else {
            return;
        };
        for source in sources {
            if let Shape::Object(object) = &source.shape {
                for (key, field) in &object.fields {
                    let path = format!("{}.{key}", origin.path);
                    self.overrides.insert(path, field.value.clone());
                }
            }
        }
    }

    pub(in crate::typescript::value_flow::machine) fn arithmetic(
        &mut self,
        receiver: &Value<'a>,
        name: &str,
        arguments: &[Value<'a>],
    ) -> Option<Value<'a>> {
        let amount = matches!(receiver.shape, Shape::Plain | Shape::Caller);
        if !amount || (receiver.origins.is_empty() && !receiver.stored) {
            return None;
        }
        let other = arguments.first()?;
        if SUMS.contains(&name) {
            return Some(receiver.clone().with(other));
        }
        if PRODUCTS.contains(&name) {
            return Some(scaled(receiver.clone(), other.clone()));
        }
        ORDERINGS.contains(&name).then(|| {
            self.rules.compare(false, receiver, other);
            Value::plain()
        })
    }
}
