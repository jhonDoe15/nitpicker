use super::{Machine, Rules};
use crate::typescript::value_flow::{Field, Object, Schema, Shape, Value};

impl<'a, R: Rules<'a>> Machine<'_, 'a, R> {
    pub(super) fn schema(&mut self, receiver: &Value<'a>, name: &str, arguments: &[Value<'a>]) -> Option<Value<'a>> {
        let Shape::Schema(schema) = &receiver.shape else {
            return None;
        };
        let input = arguments.first().cloned().unwrap_or_default();
        if !matches!(
            name,
            "parse" | "parseAsync" | "safeParse" | "safeParseAsync" | "validate" | "validateSync"
        ) {
            return Some(receiver.clone());
        }
        self.apply(&input, schema);
        if !name.starts_with("safeParse") {
            return Some(input);
        }
        let mut object = Object::default();
        for key in ["data", "output"] {
            let field = Field {
                value: input.clone(),
                written: None,
            };
            object.fields.insert(key.to_string(), field);
        }
        Some(Value::object(object))
    }

    pub fn apply(&mut self, input: &Value<'a>, schema: &Schema) {
        if let Some(origin) = input.origins.first() {
            schema.keys.iter().for_each(|key| self.rules.read(key, true));
            for path in &schema.restricted {
                self.restrict(&format!("{}{path}", origin.path));
            }
        }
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
                    built
                        .restricted
                        .extend(schema.restricted.iter().map(|path| format!(".{key}{path}")));
                    built.keys.push(key.clone());
                    built.keys.extend(schema.keys.iter().cloned());
                }
            }
            ("array", _) => {
                let schema = inner(&arguments[0]);
                if schema.literal {
                    built.restricted.push("[]".to_string());
                }
                built
                    .restricted
                    .extend(schema.restricted.iter().map(|path| format!("[]{path}")));
                built.keys.clone_from(&schema.keys);
            }
            ("union", Some(Shape::List(element))) => built.literal = inner(element).literal,
            _ => {}
        }
        Value::shaped(Shape::Schema(built.into()))
    }
}
