//! The fields and foreign keys that the associations of Sequelize add.
use crate::typescript::row_changes::flow::Flow;
use crate::typescript::row_changes::models::Field;
use crate::typescript::row_changes::values::syntax::{argument, object, property, string};
use crate::typescript::row_changes::values::{Library, Value};
use oxc_ast::ast::CallExpression;

fn lower_first(name: &str) -> String {
    let mut letters = name.chars();
    letters
        .next()
        .map_or_else(String::new, |first| first.to_lowercase().chain(letters).collect())
}

impl<'a> Flow<'_, 'a> {
    /// An association whose models or keys are not told may have added a key anywhere.
    pub(super) fn unfollowed(&mut self, call: &'a CallExpression<'a>) {
        self.world.unknown_keys = true;
        let options = argument(&call.arguments, 1).and_then(object);
        for name in ["foreignKey", "otherKey"] {
            if let Some(key) = options.and_then(|found| property(found, name)).and_then(string) {
                self.world.given_keys.insert(key.to_string());
            }
        }
    }

    pub(super) fn associate(&mut self, file: usize, source: usize, call: &'a CallExpression<'a>, method: &str) {
        let Some(target) = argument(&call.arguments, 0) else {
            return;
        };
        let target = match self.eval(file, target) {
            Value::Model { model, .. } => model,
            Value::Class(at) => match self.sequelize_class(at, 0) {
                Some(core) => self.class_model(at, Library::Sequelize, core),
                None => return self.unfollowed(call),
            },
            _ => {
                let shape = self.world.models[source].shape;
                self.world.shapes[shape].open_fields = true;
                self.unfollowed(call);
                return;
            }
        };
        let options = argument(&call.arguments, 1).and_then(|options| self.spelled(file, options));
        let option = |name: &str| options.and_then(|(_, found)| property(found, name));
        let alias = option("as").and_then(string).map(str::to_string);
        let many = matches!(method, "hasMany" | "belongsToMany");
        let target_name = lower_first(&self.world.models[target].name);
        let plural = if many {
            format!("{target_name}s")
        } else {
            target_name.clone()
        };
        let shape = self.world.models[source].shape;
        let name = alias.clone().unwrap_or(plural);
        self.world.shapes[shape]
            .fields
            .insert(name, Field::Association { model: target, many });
        let (holder, owner) = if method == "belongsTo" {
            (source, alias.unwrap_or(target_name))
        } else if method == "belongsToMany" {
            return self.unfollowed(call);
        } else {
            (target, lower_first(&self.world.models[source].name))
        };
        let given = option("foreignKey").and_then(|key| {
            string(key).or_else(|| object(key).and_then(|found| property(found, "name")).and_then(string))
        });
        let key = given.map_or_else(|| format!("{owner}Id"), str::to_string);
        let shape = self.world.models[holder].shape;
        self.world.shapes[shape].fields.entry(key).or_insert(Field::Leaf);
    }
}
