use super::shape::{Field, Object, Shape, Value};
use oxc_ast::ast::PropertyKey;
use oxc_span::Span;
use std::rc::Rc;

pub type Place = (usize, Span);

#[derive(Clone, Debug, PartialEq)]
pub struct Origin {
    pub path: String,
    pub name: String,
    pub handed: Option<Place>,
    pub listed: bool,
}

impl Origin {
    pub fn of(path: &str, name: &str) -> Origin {
        Origin {
            path: path.to_string(),
            name: name.to_string(),
            handed: None,
            listed: false,
        }
    }

    pub fn member(&self, key: &str) -> Origin {
        let name = if self.listed {
            self.name.clone()
        } else {
            format!("{}.{key}", self.name)
        };
        Origin {
            path: format!("{}.{key}", self.path),
            name,
            ..self.clone()
        }
    }

    pub fn element(&self) -> Origin {
        Origin {
            path: format!("{}[]", self.path),
            listed: true,
            ..self.clone()
        }
    }
}

pub fn key_name(key: &PropertyKey) -> Option<String> {
    key.static_name().and_then(|name| name.as_str().map(String::from))
}

const MAX_DEPTH: usize = 6;

impl<'a> Value<'a> {
    pub fn plain() -> Value<'a> {
        Value::default()
    }

    pub fn server() -> Value<'a> {
        Value {
            stored: true,
            ..Value::default()
        }
    }

    pub fn shaped(shape: Shape<'a>) -> Value<'a> {
        Value {
            shape,
            ..Value::default()
        }
    }

    pub fn caller(origin: Origin) -> Value<'a> {
        Value {
            origins: vec![origin],
            shape: Shape::Caller,
            ..Value::default()
        }
    }

    pub fn literal(text: &str) -> Value<'a> {
        Value::shaped(Shape::Literal(text.into()))
    }

    pub fn foreign(source: &str, name: &str) -> Value<'a> {
        let shape = Shape::Foreign {
            source: source.into(),
            name: name.into(),
        };
        Value {
            stored: true,
            shape,
            ..Value::default()
        }
    }

    pub fn list(element: Value<'a>) -> Value<'a> {
        Value::shaped(Shape::List(Rc::new(element)))
    }

    pub fn object(object: Object<'a>) -> Value<'a> {
        Value::shaped(Shape::Object(Rc::new(object)))
    }

    pub fn reaching(&self) -> Vec<Origin> {
        let mut found = Vec::new();
        self.gather(0, &mut found);
        found
    }

    fn gather(&self, depth: usize, found: &mut Vec<Origin>) {
        for origin in &self.origins {
            if !found.contains(origin) {
                found.push(origin.clone());
            }
        }
        if depth >= MAX_DEPTH {
            return;
        }
        match &self.shape {
            Shape::Object(object) => {
                object
                    .fields
                    .values()
                    .for_each(|field| field.value.gather(depth + 1, found));
                object.rest.iter().for_each(|rest| rest.gather(depth + 1, found));
            }
            Shape::List(element) => element.gather(depth + 1, found),
            _ => {}
        }
    }

    pub fn literals(&self, depth: usize, found: &mut Vec<Rc<str>>) {
        match &self.shape {
            Shape::Literal(text) => found.push(text.clone()),
            Shape::Object(object) if depth < MAX_DEPTH => {
                object
                    .fields
                    .values()
                    .for_each(|field| field.value.literals(depth + 1, found));
            }
            Shape::List(element) if depth < MAX_DEPTH => element.literals(depth + 1, found),
            _ => {}
        }
    }

    pub fn element(&self) -> Value<'a> {
        match &self.shape {
            Shape::List(element) => (**element).clone(),
            Shape::Caller => match self.origins.first() {
                Some(origin) => Value::caller(origin.element()),
                None => self.clone(),
            },
            _ => Value {
                shape: Shape::Plain,
                ..self.clone()
            },
        }
    }

    pub fn scalar(origins: Vec<Origin>, stored: bool, secret: bool) -> Value<'a> {
        Value {
            origins,
            stored,
            secret,
            priced: false,
            shape: Shape::Plain,
        }
    }

    pub fn with(self, other: &Value<'a>) -> Value<'a> {
        let mut origins = self.reaching();
        for origin in other.reaching() {
            if !origins.contains(&origin) {
                origins.push(origin);
            }
        }
        let priced = self.priced || other.priced;
        Value {
            priced,
            ..Value::scalar(origins, self.stored || other.stored, self.secret || other.secret)
        }
    }

    pub fn or_element(self, other: Value<'a>) -> Value<'a> {
        match (&self.shape, &other.shape) {
            (Shape::Schema(left), Shape::Schema(right)) => {
                if left.literal && !right.literal {
                    other
                } else {
                    self
                }
            }
            (Shape::Object(left), Shape::Object(right)) => {
                let mut merged = (**left).clone();
                for (key, field) in &right.fields {
                    let found = merged.fields.remove(key);
                    let field = match found {
                        Some(known) => Field {
                            written: known.written.or(field.written),
                            value: known.value.or_element(field.value.clone()),
                        },
                        None => field.clone(),
                    };
                    merged.fields.insert(key.clone(), field);
                }
                Value::object(merged)
            }
            (Shape::List(left), Shape::List(right)) => Value::list((**left).clone().or_element((**right).clone())),
            (Shape::Plain, _) if self.origins.is_empty() && !self.stored => other,
            (_, Shape::Plain) if other.origins.is_empty() && !other.stored => self,
            (Shape::Literal(_), Shape::Literal(_)) => self,
            _ => self.with(&other),
        }
    }

    pub fn either(self, other: Value<'a>) -> Value<'a> {
        let server = |value: &Value<'a>| value.stored && value.reaching().is_empty();
        match (&self.shape, &other.shape) {
            _ if server(&self) && !other.reaching().is_empty() => self,
            _ if server(&other) && !self.reaching().is_empty() => other,
            (Shape::Object(left), Shape::Object(right)) => {
                let mut merged = (**left).clone();
                for (key, field) in &right.fields {
                    let found = merged.fields.remove(key);
                    let field = match found {
                        Some(known) => Field {
                            written: known.written.or(field.written),
                            value: known.value.either(field.value.clone()),
                        },
                        None => field.clone(),
                    };
                    merged.fields.insert(key.clone(), field);
                }
                Value::object(merged)
            }
            (Shape::List(left), Shape::List(right)) => Value::list((**left).clone().either((**right).clone())),
            (Shape::Plain, _) if self.origins.is_empty() && !self.stored => other,
            (Shape::Literal(_), _) if !matches!(other.shape, Shape::Plain) => other,
            (_, Shape::Literal(_)) => self,
            (_, Shape::Plain) if other.origins.is_empty() && !other.stored => self,
            _ if self.reaching() == other.reaching() => self,
            _ => self.with(&other),
        }
    }

    pub fn hand(&mut self, place: Place) {
        for origin in &mut self.origins {
            origin.handed.get_or_insert(place);
        }
        match &mut self.shape {
            Shape::Object(object) => {
                let object = Rc::make_mut(object);
                for field in object.fields.values_mut() {
                    let place = field.written.unwrap_or(place);
                    field.value.hand(place);
                }
                if let Some(rest) = &mut object.rest {
                    rest.hand(place);
                }
            }
            Shape::List(element) => Rc::make_mut(element).hand(place),
            Shape::Request(handed) => {
                handed.get_or_insert(place);
            }
            _ => {}
        }
    }

    pub fn rename_throughout(&mut self, name: &str) {
        self.rename(name);
        match &mut self.shape {
            Shape::Object(object) => {
                let object = Rc::make_mut(object);
                object
                    .fields
                    .values_mut()
                    .for_each(|field| field.value.rename_throughout(name));
                object.rest.iter_mut().for_each(|rest| rest.rename_throughout(name));
            }
            Shape::List(element) => Rc::make_mut(element).rename_throughout(name),
            _ => {}
        }
    }

    pub fn rename(&mut self, name: &str) {
        if matches!(self.shape, Shape::Caller | Shape::Plain) {
            for origin in &mut self.origins {
                origin.name = name.to_string();
            }
        }
    }
}
