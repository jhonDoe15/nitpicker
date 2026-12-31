//! The methods that the rows and lists of any library have.
use crate::typescript::stored_secrets::eval::{Machine, Method};
use crate::typescript::stored_secrets::state::query::{Selection, Site};
use crate::typescript::stored_secrets::value::{Flavour, Id, Library, Object, Row, Value};
use std::collections::HashSet;

/// Takes off what a later `.select()` leaves out, and puts on the hidden columns it asks for.
fn apply(row: &mut Row, options: &Selection, hidden: &HashSet<String>) {
    for name in options.added.iter().filter(|name| hidden.contains(*name)) {
        row.add(name);
    }
    for name in &options.omit {
        row.remove(name);
    }
    let Some(only) = &options.only else {
        return;
    };
    let gone: Vec<String> = row
        .secrets
        .iter()
        .filter(|name| !only.contains(name))
        .cloned()
        .collect();
    for name in &gone {
        row.remove(name);
    }
}

impl Machine<'_> {
    fn stripped(&self, value: &Value) -> Vec<String> {
        let rows = self.held_rows(value, 0).into_iter();
        rows.filter_map(|id| match self.heap.get(id) {
            Object::Row(row) => self.models.find(row.library, &row.model),
            _ => None,
        })
        .flat_map(|model| model.stripped.clone())
        .collect()
    }

    /// The rows a value holds, through lists.
    pub fn held_rows(&self, value: &Value, depth: usize) -> Vec<usize> {
        let mut found = Vec::new();
        for one in value.each() {
            let Value::Ref(id) = one else {
                continue;
            };
            match self.heap.get(id) {
                Object::Row(_) => found.push(id),
                Object::List(items) if depth < 4 => found.extend(self.held_rows(items, depth + 1)),
                Object::Tuple(items) if depth < 4 => {
                    found.extend(items.iter().flat_map(|item| self.held_rows(item, depth + 1)));
                }
                _ => {}
            }
        }
        found
    }

    /// The methods of a query result: of a Mongoose query, a document, or a list.
    pub fn result_method(&mut self, module: usize, method: &Method) -> Option<Value> {
        let value = method.receiver;
        match method.name {
            "sort" | "skip" | "limit" | "exec" | "session" | "orFail" | "collation" | "read" | "where" | "hint"
            | "orderBy" | "leftJoin" | "andWhere" | "orWhere" | "take" | "addOrderBy" | "reverse" | "slice"
            | "concat" | "flat" | "toSorted" | "toReversed" | "as" | "getMany" | "save" | "reload" => {
                Some(value.clone())
            }
            "getOne" | "getOneOrFail" => Some(self.item(value)),
            "getManyAndCount" => {
                let pair = vec![value.clone(), Value::Unknown];
                Some(self.heap.add(Object::Tuple(pair)))
            }
            _ if !self.held_rows(value, 0).is_empty() => self.row_method(module, method),
            _ => None,
        }
    }

    /// What only a value that holds rows has.
    fn row_method(&mut self, module: usize, method: &Method) -> Option<Value> {
        let value = method.receiver;
        match method.name {
            "select" => Some(self.reselected(method)),
            "lean" => {
                self.leaned(value);
                Some(value.clone())
            }
            "populate" => {
                self.populate(module, value, method.arguments);
                Some(value.clone())
            }
            "toObject" | "get" => Some(self.plain_object(value)),
            "toJSON" => Some(self.copy(value, true, 0)),
            "set" | "setDataValue" => {
                if let [Value::Text(column), new, ..] = method.arguments {
                    self.put(value, column, new);
                }
                Some(value.clone())
            }
            _ => None,
        }
    }

    fn plain_object(&mut self, value: &Value) -> Value {
        let copy = self.copy(value, false, 0);
        for column in self.stripped(value) {
            self.drop_column(&copy, &column);
        }
        copy
    }

    fn leaned(&mut self, value: &Value) {
        for id in self.held_rows(value, 0) {
            if let Object::Row(row) = self.heap.get_mut(id) {
                row.flavour = Flavour::Plain;
            }
        }
    }

    fn requested(&self, arguments: &[Value]) -> Option<(String, Selection)> {
        let (path, mut options) = match arguments.first()? {
            Value::Text(path) => (path.to_string(), Selection::default()),
            other => {
                let path = self.entry(other, "path");
                let path = path.map_or_else(String::new, |path| self.texts(&path).concat());
                let select = self.entry(other, "select").map(|select| self.projection(&select));
                (path, select.unwrap_or_default())
            }
        };
        if let Some(select) = arguments.get(1) {
            options = self.projection(select);
        }
        Some((path, options))
    }

    fn populate(&mut self, module: usize, value: &Value, arguments: &[Value]) {
        let Some((path, options)) = self.requested(arguments) else {
            return;
        };
        for id in self.held_rows(value, 0) {
            self.populate_row(id, (&path, &options), module);
        }
    }

    fn populate_row(&mut self, id: Id, (path, options): (&str, &Selection), module: usize) {
        let Object::Row(row) = self.heap.get(id).clone() else {
            return;
        };
        let model = self.models.find(row.library, &row.model);
        let Some(relation) = model.and_then(|model| model.relation(path)).cloned() else {
            return;
        };
        let Some(target) = self.models.find(row.library, &relation.target).cloned() else {
            return;
        };
        let query = row.query.as_ref().map_or("", |site| site.query.as_str());
        let found = self.fetch_at(&target, options, (&Site::new(query, module), 1));
        let found = if relation.many { self.heap.list(found) } else { found };
        if let Object::Row(row) = self.heap.get_mut(id) {
            row.fields.retain(|(name, _)| name != path);
            row.fields.push((path.to_string(), found));
        }
    }

    /// `.select()` after the query: leaves columns out, or asks for hidden ones.
    fn reselected(&mut self, method: &Method) -> Value {
        let first = method.arguments.first();
        if matches!(first, Some(Value::Unknown | Value::Union(_))) {
            return Value::Unknown;
        }
        let mut options = self.argument_projection(method, 0);
        if let Some(list @ Value::Ref(_)) = first {
            let columns = self.texts(list);
            let columns = columns
                .iter()
                .map(|one| one.rsplit('.').next().unwrap_or(one).to_string());
            options.only = Some(columns.collect());
        }
        for id in self.held_rows(method.receiver, 0) {
            self.select_again(id, &options);
        }
        method.receiver.clone()
    }

    fn hidden_columns(&self, model: &str) -> HashSet<String> {
        let model = self.models.find(Library::Mongoose, model);
        let secrets = model.into_iter().flat_map(|model| model.secrets());
        secrets
            .filter(|column| column.hidden)
            .map(|column| column.name.clone())
            .collect()
    }

    fn select_again(&mut self, id: Id, options: &Selection) {
        let Object::Row(row) = self.heap.get(id) else {
            return;
        };
        let hidden = self.hidden_columns(&row.model);
        if let Object::Row(row) = self.heap.get_mut(id) {
            apply(row, options, &hidden);
        }
    }
}
