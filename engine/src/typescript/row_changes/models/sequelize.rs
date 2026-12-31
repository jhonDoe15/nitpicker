//! A Sequelize model, from `define` or `init`.
use super::{Field, Shape};
use crate::typescript::row_changes::flow::Flow;
use crate::typescript::row_changes::values::syntax::{entries, is_false, property, strings};
use crate::typescript::row_changes::values::{Library, Value};
use oxc_ast::ast::{Expression, ObjectExpression};
use std::collections::BTreeSet;

const HOOKS: [&str; 2] = ["JSON", "JSONB"];

pub fn excluded<'a>(options: &'a ObjectExpression<'a>) -> Option<BTreeSet<String>> {
    let attributes = property(options, "attributes")?;
    let exclude = crate::typescript::row_changes::values::syntax::object(attributes)
        .and_then(|found| property(found, "exclude"))
        .and_then(strings)?;
    Some(exclude.into_iter().map(str::to_string).collect())
}

impl<'a> Flow<'_, 'a> {
    pub fn columns(&mut self, file: usize, attributes: &'a Expression<'a>, shape: &mut Shape) {
        shape.files.insert(file);
        shape.columns_known = true;
        let Some((file, attributes)) = self.spelled(file, attributes) else {
            shape.open_fields = true;
            return;
        };
        let (found, open) = entries(attributes);
        shape.open_fields |= open;
        let source = self.project.files[file].parsed.text;
        for (name, value) in found {
            let kind = crate::typescript::row_changes::values::syntax::object(value)
                .and_then(|found| property(found, "type"))
                .unwrap_or(value);
            let free = HOOKS.iter().any(|json| super::schema::mentions(source, kind, json));
            let field = if free { Field::Free } else { Field::Leaf };
            shape.fields.insert(name.to_string(), field);
        }
        shape.timestamps = ["createdAt", "updatedAt"].map(str::to_string).to_vec();
    }

    pub fn model_options(&mut self, file: usize, options: &'a Expression<'a>, shape: &mut Shape) {
        let Some((file, options)) = self.spelled(file, options) else {
            return;
        };
        if property(options, "timestamps").is_some_and(is_false) {
            shape.timestamps.clear();
        }
        if let Some(default) = property(options, "defaultScope")
            && let Some((_, default)) = self.spelled(file, default)
            && let Some(hidden) = excluded(default)
        {
            shape.unselected.extend(hidden);
        }
        if let Some(scopes) = property(options, "scopes")
            && let Some((file, scopes)) = self.spelled(file, scopes)
        {
            for (name, scope) in entries(scopes).0 {
                let hidden = self.spelled(file, scope).and_then(|(_, scope)| excluded(scope));
                if let Some(hidden) = hidden {
                    shape.scopes.insert(name.to_string(), hidden);
                }
            }
        }
    }

    /// Whether the value is a connection, or a name under which one is passed around.
    pub fn is_connection(&mut self, file: usize, value: &'a Expression<'a>) -> bool {
        match self.eval(file, value) {
            Value::Connection { .. } => true,
            Value::Imported(Library::Mongoose, _) => false,
            _ => matches!(value, Expression::Identifier(name) if name.name == "sequelize"),
        }
    }
}
