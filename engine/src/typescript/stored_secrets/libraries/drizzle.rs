use super::Selection;
use crate::typescript::stored_secrets::eval::{Frame, Machine};
use crate::typescript::stored_secrets::value::{Builder, Library, Object, Value};
use std::sync::Arc;

impl Machine<'_> {
    /// The rows of a table, with the columns or the object that a `select` names.
    fn table_rows(&mut self, table: &str, selection: Option<&Value>, query: &str, module: usize) -> Value {
        match selection {
            None | Some(Value::Empty | Value::Unknown) => {
                let Some(model) = self.models.find(Library::Drizzle, table).cloned() else {
                    return Value::Unknown;
                };
                self.fetch(&model, &Selection::default(), query, module, 0)
            }
            Some(selection) => self.projected(selection, query, module, 0),
        }
    }

    /// What `{ id: users.id, author }` gives.
    fn projected(&mut self, selection: &Value, query: &str, module: usize, depth: usize) -> Value {
        let Some(fields) = self.entries(selection) else {
            return Value::Unknown;
        };
        let mut row = None;
        let mut nested = Vec::new();
        for (name, value) in fields {
            match value {
                Value::Column(table, column) => {
                    let found = self.models.find(Library::Drizzle, &table);
                    let secret = found.is_some_and(|model| model.secrets().iter().any(|one| one.name == column));
                    if secret {
                        let model = found.expect("found").clone();
                        let only = Selection {
                            only: Some(Vec::new()),
                            ..Selection::default()
                        };
                        let row = row
                            .get_or_insert_with(|| self.fetch(&model, &only, query, module, 0))
                            .clone();
                        if let Value::Ref(id) = row
                            && let Object::Row(row) = self.heap.get_mut(id)
                        {
                            row.add(&name);
                        }
                    }
                }
                Value::Model(table) => {
                    nested.push((name, self.table_rows(&table, None, query, module)));
                }
                value @ Value::Ref(_) if depth < 2 => {
                    nested.push((name, self.projected(&value, query, module, depth + 1)));
                }
                _ => {}
            }
        }
        if let Some(row) = row {
            nested.push((String::new(), row));
        }
        self.heap.record(nested)
    }

    /// `db.query.<table>.findMany(options)`.
    pub fn drizzle_relational(
        &mut self,
        table: &str,
        many: bool,
        options: &Value,
        query: &str,
        module: usize,
    ) -> Value {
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
        let row = self.fetch(&model, &selection, query, module, 0);
        if many { self.heap.list(row) } else { row }
    }

    fn drizzle_selection(&self, options: &Value, depth: usize) -> Option<Selection> {
        let mut selection = Selection::default();
        if let Value::Flag(_) = options {
            return Some(selection);
        }
        for (name, value) in self.entries(options)? {
            match name.as_str() {
                "columns" => {
                    let columns = self.entries(&value)?;
                    let (off, on): (Vec<_>, Vec<_>) = columns
                        .into_iter()
                        .partition(|(_, value)| matches!(value, Value::Flag(false)));
                    selection.omit.extend(off.into_iter().map(|(name, _)| name));
                    if !on.is_empty() {
                        selection.only = Some(on.into_iter().map(|(name, _)| name).collect());
                    }
                }
                "with" if depth < 3 => {
                    for (relation, inner) in self.entries(&value)? {
                        selection
                            .relations
                            .push((relation, self.drizzle_selection(&inner, depth + 1)?));
                    }
                }
                _ => {}
            }
        }
        Some(selection)
    }

    /// The start of `db.select()`, `db.insert(table)` and the like.
    pub fn drizzle_start(&mut self, name: &str, arguments: &[Value], query: &str) -> Option<Value> {
        let first = arguments.first();
        let builder = |table: Option<String>, selection: Option<Value>| {
            Value::Builder(Arc::new(Builder {
                table,
                selection,
                query: query.to_string(),
            }))
        };
        match name {
            "select" | "selectDistinct" => Some(builder(None, first.cloned())),
            "insert" | "update" | "delete" => match first {
                Some(Value::Model(table)) => Some(builder(Some(table.clone()), None)),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn drizzle_step(
        &mut self,
        frame: &mut Frame,
        builder: &Builder,
        name: &str,
        arguments: &[Value],
    ) -> Option<Value> {
        let first = arguments.first();
        match name {
            "from" => {
                let Some(Value::Model(table)) = first else {
                    return Some(Value::Unknown);
                };
                let row = self.table_rows(table, builder.selection.as_ref(), &builder.query, frame.module);
                Some(self.heap.list(row))
            }
            "returning" => {
                let table = builder.table.clone()?;
                let row = self.table_rows(&table, first, &builder.query, frame.module);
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
    pub fn drizzle_join(&mut self, frame: &Frame, list: &Value, table: &str, query: &str) -> Value {
        let item = self.item(list);
        let rows = self.rows(&item);
        let Some(first) = rows.first() else {
            return list.clone();
        };
        let Object::Row(row) = self.heap.get(*first) else {
            return list.clone();
        };
        let name = row.model.clone();
        let joined = self.table_rows(table, None, query, frame.module);
        let record = self.heap.record(vec![(name, item), (table.to_string(), joined)]);
        self.heap.list(record)
    }
}
