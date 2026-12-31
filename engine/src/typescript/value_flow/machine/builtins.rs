use super::expressions::{CAP, FLOOR, bounded};
use super::{Machine, Rules};
use crate::typescript::value_flow::{Origin, Shape, Value};
use oxc_ast::ast::Expression;

const PASSING_FUNCTIONS: [&str; 8] = [
    "Number",
    "String",
    "Boolean",
    "parseInt",
    "parseFloat",
    "BigInt",
    "decodeURIComponent",
    "structuredClone",
];
const BODY_READERS: [&str; 4] = ["readBody", "readValidatedBody", "getQuery", "getValidatedQuery"];
const EQUALITY_METHODS: [&str; 5] = ["equals", "eq", "isEqual", "isEqualTo", "compare"];
const MEMBERSHIP_METHODS: [&str; 3] = ["includes", "has", "indexOf"];

pub(super) fn union<'a>(values: &[Value<'a>]) -> Value<'a> {
    values
        .iter()
        .cloned()
        .reduce(|one, other| one.with(&other))
        .unwrap_or_default()
}

impl<'a, R: Rules<'a>> Machine<'_, 'a, R> {
    pub(super) fn global(name: &str, arguments: &[Value<'a>]) -> Option<Value<'a>> {
        let first = || arguments.first().cloned().unwrap_or_default();
        if PASSING_FUNCTIONS.contains(&name) {
            return Some(first());
        }
        if matches!(name, "isNaN" | "isFinite") {
            return Some(Value::plain());
        }
        BODY_READERS
            .contains(&name)
            .then(|| Value::caller(Origin::of("body", "body")))
    }

    fn namespace(&mut self, owner: &str, name: &str, arguments: &[Value<'a>]) -> Option<Value<'a>> {
        let first = || arguments.first().cloned().unwrap_or_default();
        let found = match (owner, name) {
            ("Math", "max") => bounded(FLOOR, arguments),
            ("Math", "min") => bounded(CAP, arguments),
            ("Math", _) if arguments.len() == 1 => first(),
            ("Math", _) => union(arguments),
            ("JSON", "parse" | "stringify") | ("Array" | "Buffer", "from") | ("Promise", "resolve") => first(),
            ("Object", "values") => Value::list(first().element()),
            ("Object", "entries") => Value::list(first().element()),
            ("Object", "assign") => {
                self.overwrite(arguments);
                union(arguments)
            }
            ("Object", "fromEntries" | "freeze") => first(),
            ("Promise", "all") => first(),
            ("Array", "isArray")
            | ("Object", "keys")
            | ("Number", "isInteger" | "isFinite" | "isNaN" | "isSafeInteger") => Value::plain(),
            ("Number", "parseInt" | "parseFloat") => first(),
            ("console" | "Response" | "NextResponse", _) => Value::plain(),
            _ => return None,
        };
        Some(found)
    }

    fn each(&mut self, receiver: &Value<'a>, name: &str, arguments: &[Value<'a>]) -> Option<Value<'a>> {
        let callback = arguments.first()?;
        let element = receiver.element();
        let list = [element.clone(), Value::plain(), receiver.clone()];
        let found = match name {
            "map" | "flatMap" => {
                let mapped = Value::list(self.run(callback, &list).unwrap_or_default());
                Value {
                    stored: receiver.stored,
                    ..mapped
                }
            }
            "forEach" | "every" | "some" | "findIndex" => {
                self.run(callback, &list);
                Value::plain()
            }
            "filter" => {
                self.run(callback, &list);
                receiver.clone()
            }
            "find" | "findLast" => {
                self.run(callback, &list);
                element
            }
            "reduce" => {
                let start = arguments.get(1).cloned().unwrap_or_else(|| element.clone());
                let next = [start.clone(), element, Value::plain(), receiver.clone()];
                let found = self.run(callback, &next).unwrap_or_default();
                start.either(found)
            }
            "sort" => receiver.clone(),
            _ => return None,
        };
        Some(found)
    }

    fn request(&mut self, name: &str, arguments: &[Value<'a>], receiver: &Value<'a>) -> Option<Value<'a>> {
        let key = arguments.first().and_then(|key| match &key.shape {
            Shape::Literal(key) => Some(key.clone()),
            _ => None,
        });
        let handed = match receiver.shape {
            Shape::Request(handed) => handed,
            _ => None,
        };
        let whole = |base: &str| {
            let mut origin = Origin::of(base, base);
            origin.handed = handed;
            Value::caller(origin)
        };
        let found = match name {
            "json" | "formData" | "text" | "parseBody" => whole("body"),
            "valid" => whole(if key.as_deref() == Some("query") {
                "query"
            } else {
                "body"
            }),
            "query" | "queries" => match key {
                Some(key) => self.member(&whole("query"), &key),
                None => whole("query"),
            },
            "param" => match key {
                Some(key) => self.member(&whole("params"), &key),
                None => whole("params"),
            },
            "get" | "getAll" => Value::server(),
            _ => return None,
        };
        Some(found)
    }

    /// A call that asks whether two things are equal, or whether one holds the other.
    fn equality(&mut self, receiver: &Value<'a>, name: &str, arguments: &[Value<'a>]) -> Option<Value<'a>> {
        let asks_member = MEMBERSHIP_METHODS.contains(&name) && receiver.reaching().is_empty();
        if !(asks_member || EQUALITY_METHODS.contains(&name)) {
            return None;
        }
        let stored = Value {
            stored: true,
            ..receiver.clone()
        };
        for argument in arguments {
            self.rules.compare(true, &stored, argument);
        }
        let inputs: Vec<&Value<'a>> = arguments.iter().chain([receiver]).collect();
        Some(self.rules.decided(&inputs))
    }

    pub(super) fn method(
        &mut self,
        callee: &'a Expression<'a>,
        receiver: &Value<'a>,
        name: &str,
        arguments: &[Value<'a>],
        handed: &[Value<'a>],
    ) -> Value<'a> {
        let owner = callee
            .as_member_expression()
            .map(oxc_ast::ast::MemberExpression::object);
        if let Some(Expression::Identifier(id)) = owner
            && self.symbol(id).is_none()
            && let Some(found) = self.namespace(&id.name, name, arguments)
        {
            return found;
        }
        if matches!(receiver.shape, Shape::Request(_))
            && let Some(found) = self.request(name, arguments, receiver)
        {
            return found;
        }
        if let Some(found) = self.arithmetic(receiver, name, arguments) {
            return found;
        }
        if let Some(found) = self.schema(receiver, name, arguments) {
            return found;
        }
        if let Shape::Foreign { source, .. } = &receiver.shape
            && &**source == "zod"
        {
            return Self::zod(name, arguments);
        }
        if let Some(found) = self.equality(receiver, name, arguments) {
            return found;
        }
        if matches!(
            receiver.shape,
            Shape::Object(_) | Shape::Instance(..) | Shape::Class(..) | Shape::Module(_)
        ) {
            let found = self.member(receiver, name);
            if let Some(found) = self.run(&found, handed) {
                return found;
            }
        }
        if name == "then"
            && let Some(callback) = arguments.first()
        {
            return self.run(callback, std::slice::from_ref(receiver)).unwrap_or_default();
        }
        let is_data = matches!(receiver.shape, Shape::Caller | Shape::List(_)) || !receiver.origins.is_empty();
        if (is_data || receiver.stored)
            && let Some(found) = self.each(receiver, name, arguments)
        {
            return found;
        }
        if let (Shape::List(element), "get") = (&receiver.shape, name) {
            let found = (**element).clone();
            return Value {
                stored: found.stored || receiver.stored,
                ..found
            };
        }
        if let (Shape::List(_), "push" | "unshift" | "set" | "add") = (&receiver.shape, name)
            && let Some(Expression::Identifier(id)) = owner
            && let Some(symbol) = self.symbol(id)
        {
            let kept = &arguments[usize::from(name == "set").min(arguments.len())..];
            let added = kept.iter().cloned().fold(receiver.element(), Value::or_element);
            self.set((self.module, symbol), Value::list(added));
            return Value::plain();
        }
        match &receiver.shape {
            Shape::Caller if name == "get" || name == "getAll" => {
                let key = arguments.first().and_then(|key| match &key.shape {
                    Shape::Literal(key) => Some(key.to_string()),
                    _ => None,
                });
                key.map_or_else(|| receiver.clone(), |key| self.member(receiver, &key))
            }
            Shape::Caller | Shape::List(_) => receiver.clone(),
            _ if !receiver.origins.is_empty() => receiver.clone(),
            shape => {
                let result = match shape {
                    Shape::Foreign { source, .. } => Value::foreign(source, name),
                    _ => Value::server(),
                };
                self.rules.opaque(name, arguments);
                self.callbacks(arguments);
                result
            }
        }
    }
}
