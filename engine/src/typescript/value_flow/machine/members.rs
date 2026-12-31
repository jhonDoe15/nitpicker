use super::expressions::is_price_like;
use super::{Machine, Rules};
use crate::typescript::value_flow::{Function, Origin, Place, Shape, Value, key_name};
use oxc_ast::ast::{Class, ClassElement, MethodDefinitionKind, TSType, TSTypeName};

const SECRET_WORDS: [&str; 4] = ["KEY", "SECRET", "TOKEN", "PASSWORD"];

impl<'a, R: Rules<'a>> Machine<'_, 'a, R> {
    pub fn member(&mut self, base: &Value<'a>, key: &str) -> Value<'a> {
        self.rules.read(key, matches!(base.shape, Shape::Caller));
        match &base.shape {
            Shape::Object(object) => match (object.fields.get(key), &object.rest) {
                (Some(field), _) => field.value.clone(),
                (None, Some(rest)) => {
                    let rest = rest.clone();
                    self.member(&rest, key)
                }
                (None, None) => Value::plain(),
            },
            Shape::Caller if key == "length" => Value::plain(),
            Shape::List(_) if key == "length" => Value::plain(),
            Shape::Caller => match base.origins.first() {
                Some(origin) => {
                    let found = origin.member(key);
                    if self.sealed.iter().any(|path| found.path.starts_with(path.as_str())) {
                        return Value::server();
                    }
                    let known = self.overrides.get(&found.path).cloned();
                    known.unwrap_or_else(|| Value::caller(found))
                }
                None => base.clone(),
            },
            Shape::Request(handed) => Self::of_request(base, *handed, key),
            Shape::Module(module) => self.of_module(*module, key),
            Shape::Instance(module, class) | Shape::Class(module, class) => self.of_class(*module, class, base, key),
            Shape::Foreign { source, name, .. } => {
                let name = if &**name == "*" {
                    key.to_string()
                } else {
                    format!("{name}.{key}")
                };
                let priced = base.priced || is_price_like(key);
                Value {
                    priced,
                    ..Value::foreign(source, &name)
                }
            }
            Shape::Price(_) => base.clone(),
            _ if !base.origins.is_empty() => Value::scalar(base.origins.clone(), base.stored, base.secret),
            _ if base.stored => {
                let secret = base.secret || SECRET_WORDS.iter().any(|word| key.contains(word));
                let priced = base.priced || is_price_like(key);
                Value {
                    secret,
                    priced,
                    ..Value::server()
                }
            }
            _ => Value::plain(),
        }
    }

    pub(super) fn module_default(&mut self, mut module: usize) -> Option<Value<'a>> {
        for _ in 0..4 {
            let default = self.project.find(module, "default", 0)?;
            let value = self.exported(default);
            match value.shape {
                Shape::Module(next) if next != module => module = next,
                Shape::Module(_) => return None,
                _ => return Some(value),
            }
        }
        None
    }

    fn of_module(&mut self, module: usize, key: &str) -> Value<'a> {
        if let Some(found) = self.project.find(module, key, 0) {
            return self.exported(found);
        }
        self.module_default(module)
            .map_or_else(Value::server, |default| self.member(&default, key))
    }

    fn of_request(base: &Value<'a>, handed: Option<Place>, key: &str) -> Value<'a> {
        let caller = |path: &str, name: &str| {
            let mut origin = Origin::of(path, name);
            origin.handed = handed;
            Value::caller(origin)
        };
        match key {
            "body" => caller("body", "req.body"),
            "query" | "searchParams" => caller("query", "req.query"),
            "queryStringParameters" | "multiValueQueryStringParameters" => caller("query", &format!("event.{key}")),
            "params" => caller("params", "req.params"),
            "pathParameters" => caller("params", "event.pathParameters"),
            "rawQuery" | "rawQueryString" => caller("query", &format!("event.{key}")),
            "req" | "request" | "raw" | "nextUrl" | "url" | "rawUrl" => base.clone(),
            _ => Value::server(),
        }
    }

    fn of_class(&mut self, module: usize, class: &'a Class<'a>, this: &Value<'a>, key: &str) -> Value<'a> {
        for element in &class.body.body {
            match element {
                ClassElement::MethodDefinition(method) if key_name(&method.key).as_deref() == Some(key) => {
                    let shape = Shape::Function(module, Function::Declared(&method.value), Some(this.clone().into()));
                    return Value::shaped(shape);
                }
                ClassElement::PropertyDefinition(property) if key_name(&property.key).as_deref() == Some(key) => {
                    if self.spent() {
                        return Value::server();
                    }
                    self.depth += 1;
                    let outer = std::mem::replace(&mut self.module, module);
                    let found = property
                        .value
                        .as_ref()
                        .map_or_else(Value::server, |value| self.evaluate(value));
                    self.module = outer;
                    self.depth -= 1;
                    return found;
                }
                ClassElement::MethodDefinition(method) if method.kind == MethodDefinitionKind::Constructor => {
                    let parameter = method.value.params.items.iter().find(|parameter| {
                        parameter
                            .pattern
                            .get_binding_identifier()
                            .is_some_and(|id| id.name == key)
                    });
                    if let Some(annotation) = parameter.and_then(|parameter| parameter.type_annotation.as_ref()) {
                        return self.of_type(module, &annotation.type_annotation);
                    }
                }
                _ => {}
            }
        }
        Value::server()
    }

    pub fn of_type(&mut self, module: usize, annotation: &'a TSType<'a>) -> Value<'a> {
        let TSType::TSTypeReference(reference) = annotation else {
            return Value::server();
        };
        let TSTypeName::IdentifierReference(name) = &reference.type_name else {
            return Value::server();
        };
        let found = self.top(module, &name.name);
        match found.shape {
            Shape::Class(module, class) => Value::shaped(Shape::Instance(module, class)),
            _ => found,
        }
    }
}
