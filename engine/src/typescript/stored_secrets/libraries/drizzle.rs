//! The queries of Drizzle: relational ones, and the ones that are put together step by step.
use crate::typescript::stored_secrets::eval::{Machine, Method};
use crate::typescript::stored_secrets::state::query::{Selection, Site};
use crate::typescript::stored_secrets::value::{Builder, Library, Object, Value};
use std::sync::Arc;

/// Splits `columns: { a: false, b: true }` into what is left out and what is named.
fn choose_columns(selection: &mut Selection, columns: Vec<(String, Value)>) {
    let (off, on): (Vec<_>, Vec<_>) = columns
        .into_iter()
        .partition(|(_, value)| matches!(value, Value::Flag(false)));
    selection.omit.extend(off.into_iter().map(|(name, _)| name));
    if !on.is_empty() {
        selection.only = Some(on.into_iter().map(|(name, _)| name).collect());
    }
}

impl Machine<'_> {
    /// The rows of a table, with the columns or the object that a `select` names.
    fn table_rows(&mut self, table: &str, selection: Option<&Value>, site: &Site) -> Value {
        match selection {
            None | Some(Value::Empty | Value::Unknown) => {
                let Some(model) = self.models.find(Library::Drizzle, table).cloned() else {
                    return Value::Unknown;
                };
                self.fetch(&model, &Selection::default(), site)
            }
            Some(selection) => self.projected(selection, (site, 0)),
        }
    }

    /// What `{ id: users.id, author }` gives.
    fn projected(&mut self, selection: &Value, (site, depth): (&Site, usize)) -> Value {
        let Some(fields) = self.entries(selection) else {
            return Value::Unknown;
        };
        let mut row = None;
        let mut nested = Vec::new();
        for (name, value) in fields {
            match value {
                Value::Column(table, column) => self.secret_column(&mut row, (&table, &column, &name), site),
                Value::Model(table) => {
                    nested.push((name, self.table_rows(&table, None, site)));
                }
                value @ Value::Ref(_) if depth < 2 => {
                    nested.push((name, self.projected(&value, (site, depth + 1))));
                }
                _ => {}
            }
        }
        if let Some(row) = row {
            nested.push((String::new(), row));
        }
        self.heap.record(nested)
    }

    /// Puts a selected secret on the row that holds them, under the name it is selected as.
    fn secret_column(&mut self, row: &mut Option<Value>, (table, column, name): (&str, &str, &str), site: &Site) {
        let Some(model) = self.models.find(Library::Drizzle, table) else {
            return;
        };
        if !model.secrets().iter().any(|one| one.name == column) {
            return;
        }
        let model = model.clone();
        let only = Selection {
            only: Some(Vec::new()),
            ..Selection::default()
        };
        let row = row.get_or_insert_with(|| self.fetch(&model, &only, site)).clone();
        if let Value::Ref(id) = row
            && let Object::Row(row) = self.heap.get_mut(id)
        {
            row.add(name);
        }
    }

    /// `db.query.<table>.findMany(options)`.
    pub fn drizzle_relational(&mut self, (table, many): (&str, bool), options: &Value, site: &Site) -> Value {
        let Some(model) = self.models.find(Library::Drizzle, table).cloned() else {
            return Value::Unknown;
        };
        let options = match options {
            Value::Empty | Value::Unknown => self.heap.record(Vec::new()),
            options => options.clone(),
        };
        let Some(selection) = self.drizzle_selection(&options, 0) else {
            return Value::Unknown;
        };
        let row = self.fetch(&model, &selection, site);
        if many { self.heap.list(row) } else { row }
    }

    fn drizzle_selection(&self, options: &Value, depth: usize) -> Option<Selection> {
        let mut selection = Selection::default();
        if let Value::Flag(_) = options {
            return Some(selection);
        }
        for (name, value) in self.entries(options)? {
            match name.as_str() {
                "columns" => choose_columns(&mut selection, self.entries(&value)?),
                "with" if depth < 3 => selection.relations.extend(self.drizzle_with(&value, depth)?),
                _ => {}
            }
        }
        Some(selection)
    }

    fn drizzle_with(&self, relations: &Value, depth: usize) -> Option<Vec<(String, Selection)>> {
        self.entries(relations)?
            .into_iter()
            .map(|(relation, inner)| Some((relation, self.drizzle_selection(&inner, depth + 1)?)))
            .collect()
    }

    pub fn drizzle_step(&mut self, module: usize, builder: &Builder, method: &Method) -> Option<Value> {
        let first = method.arguments.first();
        let site = Site::new(&builder.query, module);
        match method.name {
            "from" => {
                let Some(Value::Model(table)) = first else {
                    return Some(Value::Unknown);
                };
                let row = self.table_rows(table, builder.selection.as_ref(), &site);
                Some(self.heap.list(row))
            }
            "returning" => {
                let table = builder.table.clone()?;
                let row = self.table_rows(&table, first, &site);
                Some(self.heap.list(row))
            }
            _ => Some(Value::Builder(Arc::new(Builder {
                table: builder.table.clone(),
                selection: builder.selection.clone(),
                query: builder.query.clone(),
            }))),
        }
    }

    /// `.innerJoin(users, ...)` puts the joined row beside the one of the first table.
    pub fn drizzle_join(&mut self, list: &Value, table: &str, site: &Site) -> Value {
        let item = self.item(list);
        let rows = self.rows(&item);
        let Some(first) = rows.first() else {
            return list.clone();
        };
        let Object::Row(row) = self.heap.get(*first) else {
            return list.clone();
        };
        let name = row.model.clone();
        let joined = self.table_rows(table, None, site);
        let record = self.heap.record(vec![(name, item), (table.to_string(), joined)]);
        self.heap.list(record)
    }
}
