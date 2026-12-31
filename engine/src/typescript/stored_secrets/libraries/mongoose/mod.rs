//! Mongoose queries.
mod result;

use crate::typescript::stored_secrets::eval::{Machine, Method};
use crate::typescript::stored_secrets::models::Model;
use crate::typescript::stored_secrets::state::query::{Selection, Site};
use crate::typescript::stored_secrets::value::{Library, Value};

/// What `'-password name +email'` or `{ password: 0 }` asks for.
fn words(text: &str, selection: &mut Selection) {
    let mut only = Vec::new();
    for word in text.split_whitespace() {
        if let Some(name) = word.strip_prefix('-') {
            selection.omit.push(name.to_string());
        } else if let Some(name) = word.strip_prefix('+') {
            selection.added.push(name.to_string());
        } else {
            only.push(word.to_string());
        }
    }
    if !only.is_empty() {
        selection.only = Some(only);
    }
}

fn switches(fields: Vec<(String, Value)>, selection: &mut Selection) {
    for (name, value) in fields {
        if matches!(value, Value::Flag(false) | Value::Empty) {
            selection.omit.push(name);
        } else {
            selection.added.push(name);
        }
    }
}

impl Machine<'_> {
    pub(super) fn projection(&self, value: &Value) -> Selection {
        let mut found = Selection::default();
        match value {
            Value::Text(text) => words(text, &mut found),
            value if !self.texts(value).is_empty() => words(&self.texts(value).join(" "), &mut found),
            value => switches(self.entries(value).unwrap_or_default(), &mut found),
        }
        found
    }

    fn documents(&mut self, model: &Model, (options, many): (&Selection, bool), site: &Site) -> Value {
        let row = self.fetch(model, options, site);
        if many { self.heap.list(row) } else { row }
    }

    /// The projection that is the argument at `at`.
    pub(super) fn argument_projection(&self, method: &Method, at: usize) -> Selection {
        let argument = method.arguments.get(at);
        argument.map_or_else(Selection::default, |value| self.projection(value))
    }

    /// The `projection` of the options of `findByIdAndUpdate` and the like.
    fn option_projection(&self, method: &Method) -> Selection {
        let options = method.arguments.get(2);
        let projection = options.and_then(|options| self.entry(options, "projection"));
        projection.map_or_else(Selection::default, |value| self.projection(&value))
    }

    /// `User.findById(id)` and the like.
    pub fn mongoose_static(&mut self, module: usize, model: &str, method: &Method) -> Option<Value> {
        let name = self.named.get(model).map_or(model, String::as_str);
        let model = self.models.find(Library::Mongoose, name)?.clone();
        let site = Site::new(method.query, module);
        let (selection, many) = match method.name {
            "find" => (self.argument_projection(method, 1), true),
            "findOne" | "findById" => (self.argument_projection(method, 1), false),
            "findByIdAndUpdate" | "findOneAndUpdate" | "findByIdAndDelete" | "findOneAndDelete" => {
                (self.option_projection(method), false)
            }
            "create" => return Some(self.created(&model, &site)),
            "aggregate" => return Some(self.aggregated(&model, method.arguments.first(), &site)),
            "countDocuments" | "exists" | "updateOne" | "updateMany" | "deleteOne" | "deleteMany" | "count" => {
                return Some(Value::Unknown);
            }
            _ => return None,
        };
        Some(self.documents(&model, (&selection, many), &site))
    }
}
