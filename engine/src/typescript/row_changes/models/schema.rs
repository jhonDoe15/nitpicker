//! A Mongoose schema, from the object that spells out its fields.
use super::{Field, Fields, Shape};
use crate::typescript::row_changes::flow::Flow;
use crate::typescript::row_changes::values::syntax::{bare, entries, is_false, is_true, object, property, string};
use crate::typescript::row_changes::values::{At, Library, Value};
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, NewExpression, ObjectExpression};
use oxc_span::GetSpan;

const PRIMITIVES: [&str; 9] = [
    "String",
    "Number",
    "Boolean",
    "Date",
    "Buffer",
    "BigInt",
    "Decimal128",
    "ObjectId",
    "UUID",
];

pub fn joined(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{prefix}.{name}")
    }
}

impl<'a> Flow<'_, 'a> {
    /// The fields an object spells out. A spread or a computed name leaves the shape open to others.
    pub fn fields(&mut self, file: usize, given: &'a ObjectExpression<'a>, shape: &mut Shape, prefix: &str) -> Fields {
        let (entries, open) = entries(given);
        shape.open_fields |= open;
        let mut fields = Fields::new();
        for (name, value) in entries {
            let at = joined(prefix, name);
            let field = self.schema_field(file, value, shape, &at);
            fields.insert(name.to_string(), field);
        }
        fields
    }

    fn schema_field(&mut self, file: usize, value: &'a Expression<'a>, shape: &mut Shape, at: &str) -> Field {
        match bare(value) {
            Expression::ObjectExpression(inner) => self.object_field(file, inner, shape, at),
            Expression::ArrayExpression(array) => {
                let element = array.elements.first().and_then(|element| element.as_expression());
                let element = match element {
                    Some(element) if object(element).is_some_and(|found| found.properties.is_empty()) => Field::Free,
                    Some(element) => match object(element) {
                        Some(found) if property(found, "type").is_none() => {
                            let mut inner = Shape::default();
                            inner.fields = self.fields(file, found, &mut inner, "");
                            Field::Sub(self.world.add_shape(inner))
                        }
                        _ => self.schema_field(file, element, shape, at),
                    },
                    None => Field::Free,
                };
                Field::List(Box::new(element))
            }
            Expression::Identifier(name) if name.name == "Map" => Field::Map,
            Expression::Identifier(name) if PRIMITIVES.contains(&name.name.as_str()) => Field::Leaf,
            other => match self.eval(file, other) {
                Value::Object((file, id)) => match self.project.files[file].kind(id) {
                    AstKind::ObjectExpression(found) => self.object_field(file, found, shape, at),
                    _ => Field::Free,
                },
                Value::Schema(at) => Field::Sub(self.schema_shape(at)),
                Value::Imported(Library::Mongoose, name) if PRIMITIVES.contains(&&*name) => Field::Leaf,
                _ => Field::Free,
            },
        }
    }

    fn object_field(&mut self, file: usize, inner: &'a ObjectExpression<'a>, shape: &mut Shape, at: &str) -> Field {
        match property(inner, "type") {
            Some(kind) if object(kind).is_some_and(|kind| property(kind, "type").is_none()) => Field::Free,
            Some(kind) => {
                if property(inner, "select").is_some_and(is_false) {
                    shape.unselected.insert(at.to_string());
                }
                if let Some(alias) = property(inner, "alias").and_then(string) {
                    shape.fields.insert(alias.to_string(), Field::Virtual);
                }
                let target = property(inner, "ref").and_then(string);
                match self.schema_field(file, kind, shape, at) {
                    Field::List(element) if target.is_some() && matches!(*element, Field::Leaf) => {
                        Field::List(Box::new(Field::Ref(target.unwrap_or_default().to_string())))
                    }
                    Field::Leaf => target.map_or(Field::Leaf, |name| Field::Ref(name.to_string())),
                    found => found,
                }
            }
            None if inner.properties.is_empty() => Field::Free,
            None => Field::Nested(self.fields(file, inner, shape, at)),
        }
    }

    pub fn schema_shape(&mut self, at: At) -> usize {
        if let Some(shape) = self.world.schema_at.get(&at) {
            return *shape;
        }
        let index = self.world.add_shape(Shape::default());
        self.world.schema_at.insert(at, index);
        if let AstKind::NewExpression(made) = self.project.files[at.0].kind(at.1) {
            let shape = self.new_schema(at.0, made);
            self.world.shapes[index] = shape;
        }
        index
    }

    fn new_schema(&mut self, file: usize, made: &'a NewExpression<'a>) -> Shape {
        let mut shape = Shape::default();
        shape.files.insert(file);
        let mut arguments = made.arguments.iter().filter_map(|argument| argument.as_expression());
        if let Some(definition) = arguments.next() {
            match self.spelled(file, definition) {
                Some((file, definition)) => {
                    shape.files.insert(file);
                    let fields = self.fields(file, definition, &mut shape, "");
                    shape.fields.extend(fields);
                }
                None => shape.open_fields = true,
            }
        }
        if let Some(options) = arguments.next() {
            self.schema_options(file, options, &mut shape);
        }
        shape
    }

    /// The object literal that an expression stands for.
    pub fn spelled(&mut self, file: usize, value: &'a Expression<'a>) -> Option<(usize, &'a ObjectExpression<'a>)> {
        if let Some(found) = object(value) {
            return Some((file, found));
        }
        match self.eval(file, value) {
            Value::Object((file, id)) => match self.project.files[file].kind(id) {
                AstKind::ObjectExpression(found) => Some((file, found)),
                _ => None,
            },
            _ => None,
        }
    }

    fn schema_options(&mut self, file: usize, options: &'a Expression<'a>, shape: &mut Shape) {
        let Some((file, options)) = self.spelled(file, options) else {
            shape.open_all = true;
            return;
        };
        let (found, open) = entries(options);
        shape.open_all |= open;
        for (name, value) in found {
            match name {
                "timestamps" => shape.timestamps = timestamps(value),
                "strict" => shape.loose = !is_true(value),
                "toJSON" => self.transform(file, value, shape),
                "versionKey" => shape.no_version = is_false(value),
                "methods" => self.methods(file, value, shape),
                "virtuals" => match self.spelled(file, value) {
                    Some((_, virtuals)) => {
                        let (virtuals, open) = entries(virtuals);
                        shape.open_fields |= open;
                        let names = virtuals.into_iter().map(|(name, _)| (name.to_string(), Field::Virtual));
                        shape.fields.extend(names);
                    }
                    None => shape.open_fields = true,
                },
                _ => {}
            }
        }
    }
}

pub fn timestamps(value: &Expression) -> Vec<String> {
    let defaults = ["createdAt", "updatedAt"];
    if is_true(value) {
        return defaults.map(str::to_string).to_vec();
    }
    let Some(given) = object(value) else {
        return Vec::new();
    };
    let name = |key: &str| match property(given, key) {
        Some(value) if is_false(value) => None,
        Some(value) => string(value).map(str::to_string).or_else(|| Some(key.to_string())),
        None => Some(key.to_string()),
    };
    defaults.into_iter().filter_map(name).collect()
}

/// Whether the span of an expression holds `text`.
pub fn mentions(source: &str, value: &Expression, text: &str) -> bool {
    let span = value.span();
    source
        .get(span.start as usize..span.end as usize)
        .is_some_and(|found| found.contains(text))
}
