//! Zod schemas, the helpers that pick and omit, `class-transformer` and SQL.
use crate::typescript::stored_secrets::eval::Machine;
use crate::typescript::stored_secrets::models::classes;
use crate::typescript::stored_secrets::names::may_be_secret;
use crate::typescript::stored_secrets::value::{Flavour, Library, Object, Schema, Value};

/// The columns of `SELECT a, b FROM t` or `RETURNING *`, and the table; `*` is `None`.
struct Statement {
    table: String,
    columns: Option<Vec<String>>,
    written: Vec<String>,
}

fn name_of(part: &str) -> String {
    let last = part.split_whitespace().last().unwrap_or_default();
    last.rsplit('.')
        .next()
        .unwrap_or_default()
        .trim_matches(['"', '`', '(', ')', ';'])
        .to_string()
}

fn statement(sql: &str) -> Option<Statement> {
    let text = sql.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = text.to_ascii_lowercase();
    let after = |word: &str| lower.find(word).map(|at| &text[at + word.len()..]);
    let first = |rest: &str| {
        name_of(
            rest.split_whitespace()
                .next()
                .unwrap_or_default()
                .split('(')
                .next()
                .unwrap_or_default(),
        )
    };
    let columns = |list: &str| {
        let names: Vec<String> = list.split(',').map(name_of).collect();
        (!names.iter().any(|name| name.ends_with('*'))).then_some(names)
    };
    if lower.starts_with("select ") {
        let from = lower.find(" from ")?;
        let table = first(&text[from + 6..]);
        return Some(Statement {
            table,
            columns: columns(&text[7..from]),
            written: Vec::new(),
        });
    }
    let table = first(
        after("insert into ")
            .or_else(|| after("update "))
            .or_else(|| after("delete from "))?,
    );
    let returning = after(" returning ")?;
    let written = match lower.starts_with("insert") {
        true => text.split_once('(').and_then(|(_, rest)| rest.split_once(')')),
        false => None,
    };
    let written = written
        .map(|(list, _)| list.split(',').map(name_of).collect())
        .unwrap_or_default();
    Some(Statement {
        table,
        columns: columns(returning),
        written,
    })
}

impl Machine<'_> {
    /// `pool.query(sql)`: the rows the statement gives back.
    pub fn sql(&mut self, sql: &str, query: &str, module: usize) -> Value {
        let Some(found) = statement(sql) else {
            return Value::Unknown;
        };
        let name = found.table.strip_suffix('s').unwrap_or(&found.table);
        let row = self.unknown_row(name, Library::Sql, query, module);
        if let Value::Ref(id) = row
            && let Object::Row(row) = self.heap.get_mut(id)
        {
            let named = found.columns.clone().unwrap_or(found.written);
            for column in named {
                if may_be_secret(&column) {
                    row.add(&column);
                } else {
                    row.others.push(column);
                }
            }
            row.open = found.columns.is_none();
        }
        let rows = self.heap.list(row);
        self.heap.record(vec![("rows".to_string(), rows)])
    }

    /// `z.object({...})` and the other builders of Zod.
    pub fn zod_builder(&mut self, name: &str, arguments: &[Value]) -> Value {
        let first = arguments.first();
        let keys = |machine: &Self| {
            first
                .and_then(|shape| machine.entries(shape))
                .map(|fields| fields.into_iter().map(|(key, _)| key).collect())
        };
        match name {
            "object" | "strictObject" => keys(self).map_or(Value::Unknown, |keys| {
                Value::Schema(Box::new(Schema::Object(keys, false)))
            }),
            "looseObject" => keys(self).map_or(Value::Unknown, |keys| {
                Value::Schema(Box::new(Schema::Object(keys, true)))
            }),
            "array" => match first {
                Some(Value::Schema(inner)) => Value::Schema(Box::new(Schema::List(inner.clone()))),
                _ => Value::Unknown,
            },
            _ => Value::Unknown,
        }
    }

    pub fn schema_method(&mut self, schema: &Schema, name: &str, arguments: &[Value]) -> Value {
        match (name, schema) {
            ("passthrough" | "loose", Schema::Object(keys, _)) => {
                Value::Schema(Box::new(Schema::Object(keys.clone(), true)))
            }
            ("strict" | "strip" | "readonly" | "optional" | "nullable" | "describe", schema) => {
                Value::Schema(Box::new(schema.clone()))
            }
            ("array", schema) => Value::Schema(Box::new(Schema::List(Box::new(schema.clone())))),
            ("parse" | "parseAsync", schema) => arguments
                .first()
                .map_or(Value::Unknown, |value| self.keep(value, schema)),
            ("safeParse" | "safeParseAsync", schema) => {
                let data = arguments
                    .first()
                    .map_or(Value::Unknown, |value| self.keep(value, schema));
                self.heap.record(vec![("data".to_string(), data)])
            }
            _ => Value::Unknown,
        }
    }

    /// What a value holds once `schema` has read it.
    pub fn keep(&mut self, value: &Value, schema: &Schema) -> Value {
        match schema {
            Schema::List(inner) => {
                let item = self.item(value);
                let item = self.keep(&item, inner);
                self.heap.list(item)
            }
            Schema::Object(_, true) => value.clone(),
            Schema::Object(keys, false) => {
                let copy = self.copy(value, false, 0);
                for id in self.held_rows(&copy, 0) {
                    if let Object::Row(row) = self.heap.get_mut(id) {
                        let gone: Vec<String> = row
                            .secrets
                            .iter()
                            .filter(|name| !keys.contains(name))
                            .cloned()
                            .collect();
                        gone.iter().for_each(|name| row.remove(name));
                        row.open = false;
                        row.fields.retain(|(name, _)| keys.contains(name));
                    }
                }
                copy
            }
        }
    }

    /// `omit(row, keys)` of lodash.
    pub fn omitted(&mut self, value: &Value, arguments: &[Value]) -> Value {
        let copy = self.copy(value, false, 0);
        let keys: Vec<String> = arguments.iter().flat_map(|one| self.texts(one)).collect();
        if keys.is_empty() {
            return Value::Unknown;
        }
        keys.iter().for_each(|key| self.drop_column(&copy, key));
        copy
    }

    /// `pick(row, ...keys)` of lodash.
    pub fn picked(&mut self, value: &Value, arguments: &[Value]) -> Value {
        let keys: Vec<String> = arguments.iter().flat_map(|one| self.texts(one)).collect();
        let schema = Schema::Object(keys, false);
        self.keep(value, &schema)
    }

    /// What the `@Exclude()` and `@Expose()` of the class that a row is turned into let through.
    fn as_view(&mut self, view: Option<&Value>, row: Value) -> Value {
        let Some(Value::Class(class, _)) = view else {
            return row;
        };
        if classes::has(&class.decorators, "Exclude") {
            let exposed = class.properties.iter();
            let exposed = exposed.filter(|property| classes::has(&property.decorators, "Expose"));
            let keys = exposed.map(|property| property.name.clone()).collect();
            return self.keep(&row, &Schema::Object(keys, false));
        }
        for property in &class.properties {
            if property.decorators.iter().any(|one| {
                let (name, arguments) = classes::decorator(one);
                name == "Exclude" && !classes::says(arguments, "toPlainOnly", true)
            }) {
                self.drop_column(&row, &property.name);
            }
        }
        row
    }

    /// `plainToInstance(View, row, options)` and `instanceToPlain(row)`.
    pub fn transformed(&mut self, name: &str, arguments: &[Value]) -> Value {
        match name {
            "plainToInstance" | "plainToClass" => {
                let strict = arguments
                    .get(2)
                    .and_then(|options| self.entry(options, "excludeExtraneousValues"));
                match (strict, arguments.get(1)) {
                    (Some(Value::Flag(true)), _) | (_, None) => Value::Unknown,
                    (_, Some(value)) => {
                        let copy = self.copy(value, false, 0);
                        self.as_view(arguments.first(), copy)
                    }
                }
            }
            _ => {
                let Some(value) = arguments.first() else {
                    return Value::Unknown;
                };
                let copy = self.copy(value, false, 0);
                let marked: Vec<(usize, Vec<String>)> = self
                    .held_rows(value, 0)
                    .into_iter()
                    .filter_map(|id| match self.heap.get(id) {
                        Object::Row(row) if row.flavour == Flavour::Entity => Some((id, row.excluded.clone())),
                        _ => None,
                    })
                    .collect();
                let excluded: Vec<String> = marked.into_iter().flat_map(|(_, names)| names).collect();
                excluded.iter().for_each(|name| self.drop_column(&copy, name));
                copy
            }
        }
    }
}
