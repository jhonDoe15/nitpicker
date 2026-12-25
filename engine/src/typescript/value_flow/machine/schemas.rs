use super::{Machine, Rules};
use crate::typescript::value_flow::{Check, Field, Object, Schema, Shape, Value};

const PARSERS: [&str; 6] = [
    "parse",
    "parseAsync",
    "safeParse",
    "safeParseAsync",
    "validate",
    "validateSync",
];
const CHECKS: [&str; 3] = ["refine", "superRefine", "transform"];
const MAX_PARTS: usize = 400;

fn member_of<'a, R: Rules<'a>>(machine: &mut Machine<'_, 'a, R>, input: &Value<'a>, path: &str) -> Value<'a> {
    path.split('.').skip(1).fold(input.clone(), |found, part| {
        let key = part.trim_end_matches("[]");
        let found = machine.member(&found, key);
        part[key.len()..]
            .split("[]")
            .skip(1)
            .fold(found, |list, _| list.element())
    })
}

fn within<'a>(built: &mut Schema<'a>, prefix: &str, inner: &Schema<'a>) {
    built.closed |= inner.closed;
    built
        .restricted
        .extend(inner.restricted.iter().map(|path| format!("{prefix}{path}")));
    built.keys.extend(inner.keys.iter().cloned());
    built.checks.extend(inner.checks.iter().map(|check| Check {
        path: format!("{prefix}{}", check.path),
        ..check.clone()
    }));
}

fn limited(mut built: Schema<'_>) -> Schema<'_> {
    built.keys.sort();
    built.keys.dedup();
    if built.restricted.len() + built.keys.len() + built.checks.len() <= MAX_PARTS {
        return built;
    }
    Schema {
        closed: true,
        ..Schema::default()
    }
}

impl<'a, R: Rules<'a>> Machine<'_, 'a, R> {
    pub(super) fn schema(&mut self, receiver: &Value<'a>, name: &str, arguments: &[Value<'a>]) -> Option<Value<'a>> {
        let Shape::Schema(schema) = &receiver.shape else {
            return None;
        };
        let input = arguments.first().cloned().unwrap_or_default();
        if CHECKS.contains(&name) {
            let mut checked = (**schema).clone();
            checked.checks.push(Check {
                path: String::new(),
                rewrites: name == "transform",
                callback: input,
            });
            return Some(Value::shaped(Shape::Schema(limited(checked).into())));
        }
        if !PARSERS.contains(&name) {
            return Some(receiver.clone());
        }
        let parsed = self.apply(&input, schema);
        if !name.starts_with("safeParse") {
            return Some(parsed);
        }
        let mut object = Object::default();
        for key in ["data", "output"] {
            let field = Field {
                value: parsed.clone(),
                written: None,
            };
            object.fields.insert(key.to_string(), field);
        }
        Some(Value::object(object))
    }

    pub fn apply(&mut self, input: &Value<'a>, schema: &Schema<'a>) -> Value<'a> {
        let Some(origin) = input.origins.first() else {
            return input.clone();
        };
        if schema.closed {
            self.sealed.push(origin.path.clone());
            return Value::server();
        }
        schema.keys.iter().for_each(|key| self.rules.read(key, true));
        for path in &schema.restricted {
            self.restrict(&format!("{}{path}", origin.path));
        }
        let mut parsed = input.clone();
        for check in &schema.checks {
            let read = member_of(self, &parsed, &check.path);
            let found = self.run(&check.callback, &[read.clone(), Value::server()]);
            let readable = found.is_some();
            let global = matches!(check.callback.shape, Shape::Plain) && !check.callback.stored;
            if !readable && !global {
                self.rules.opaque("refine", std::slice::from_ref(&read));
            }
            let rewritten = match found {
                Some(found) => found,
                None if global => continue,
                None => Value::server(),
            };
            if !check.rewrites {
                continue;
            }
            if check.path.is_empty() {
                parsed = rewritten;
            } else {
                self.overrides
                    .insert(format!("{}{}", origin.path, check.path), rewritten);
            }
        }
        parsed
    }

    pub(super) fn zod(&mut self, name: &str, arguments: &[Value<'a>]) -> Value<'a> {
        let mut built = Schema {
            literal: matches!(name, "literal" | "enum" | "nativeEnum"),
            ..Schema::default()
        };
        let inner = |value: &Value<'a>| match &value.shape {
            Shape::Schema(schema) => schema.clone(),
            _ => Default::default(),
        };
        match (name, arguments.first().map(|first| &first.shape)) {
            ("object" | "strictObject" | "looseObject", Some(Shape::Object(object))) => {
                for (key, field) in &object.fields {
                    let schema = inner(&field.value);
                    if schema.literal {
                        built.restricted.push(format!(".{key}"));
                    }
                    built.keys.push(key.clone());
                    within(&mut built, &format!(".{key}"), &schema);
                }
            }
            ("array", _) => {
                let schema = inner(&arguments[0]);
                if schema.literal {
                    built.restricted.push("[]".to_string());
                }
                within(&mut built, "[]", &schema);
            }
            ("union", Some(Shape::List(element))) => built.literal = inner(element).literal,
            _ => {}
        }
        Value::shaped(Shape::Schema(limited(built).into()))
    }
}
