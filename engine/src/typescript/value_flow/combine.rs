use super::shape::{Field, Shape, Value};

fn same_paths(left: &Value, right: &Value) -> bool {
    let paths = |value: &Value| {
        value
            .origins
            .iter()
            .map(|origin| origin.path.clone())
            .collect::<Vec<_>>()
    };
    paths(left) == paths(right)
}

fn is_empty_json(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }
    trimmed
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
        .or_else(|| trimmed.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')))
        .is_some_and(|inner| inner.trim().is_empty())
}

impl<'a> Value<'a> {
    /// Whether the value has no known source: not a request, and not what the server stored.
    pub fn is_unsourced(&self) -> bool {
        self.origins.is_empty() && !self.stored
    }

    pub fn is_only_stored(&self) -> bool {
        self.stored && self.reaching().is_empty()
    }

    pub fn is_empty_default(&self) -> bool {
        let empty = match &self.shape {
            Shape::Plain => true,
            Shape::Literal(text) => is_empty_json(text),
            Shape::Object(object) => object.fields.is_empty() && object.rest.is_none(),
            Shape::List(element) => element.is_empty_default(),
            _ => false,
        };
        empty && !self.stored && self.origins.is_empty()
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
            (Shape::Plain, _) if self.is_unsourced() => other,
            (_, Shape::Plain) if other.is_unsourced() => self,
            (Shape::Literal(_), Shape::Literal(_)) => self,
            _ => self.with(&other),
        }
    }

    pub fn either(self, other: Value<'a>) -> Value<'a> {
        let server = |value: &Value<'a>| value.is_only_stored();
        let constant = |value: &Value<'a>| matches!(value.shape, Shape::Literal(_)) && value.reaching().is_empty();
        match (&self.shape, &other.shape) {
            _ if constant(&self) && server(&other) => other,
            _ if constant(&other) && server(&self) => self,
            (Shape::Caller, Shape::Caller) if same_paths(&self, &other) => self,
            (Shape::Caller, _) if other.is_empty_default() => self,
            (_, Shape::Caller) if self.is_empty_default() => other,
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
            (Shape::Plain, _) if self.is_unsourced() => other,
            (Shape::Literal(_), _) | (_, Shape::Literal(_)) => self.literal_or(other),
            (_, Shape::Plain) if other.is_unsourced() => self,
            _ if self.reaching() == other.reaching() => self,
            _ => self.with(&other),
        }
    }

    /// `either`, where one side is a text the code writes out. Two different texts are neither.
    fn literal_or(self, other: Value<'a>) -> Value<'a> {
        match (&self.shape, &other.shape) {
            (Shape::Literal(one), Shape::Literal(another)) if one != another => Value {
                shape: Shape::Plain,
                ..self.with(&other)
            },
            (Shape::Literal(_), Shape::Plain) if other.is_unsourced() || self.reaching() == other.reaching() => self,
            (Shape::Literal(_), Shape::Plain) => self.with(&other),
            (Shape::Literal(_), _) => other,
            _ => self,
        }
    }
}
