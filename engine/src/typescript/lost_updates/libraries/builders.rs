//! Drizzle, Knex, Kysely, Supabase and the query builder of TypeORM: a query is built first and run when awaited.
use super::clients::{Condition, database_of_import, items, transactions::level_in, transactions::level_of};
use crate::typescript::lost_updates::eval::Machine;
use crate::typescript::lost_updates::eval::access::named_table;
use crate::typescript::lost_updates::judge::Via;
use crate::typescript::lost_updates::project::databases::Database;
use crate::typescript::lost_updates::value::{Builder, Client, Library, Segment, Table, Value};
use std::rc::Rc;

const TABLES: [&str; 4] = ["pgTable", "mysqlTable", "sqliteTable", "table"];
const LIMITS: [&str; 12] = [
    "gt", "gte", "lt", "lte", "ne", "neq", "not", "in", "inArray", "is", "isNull", "whereIn",
];
const LOCKS: [&str; 4] = ["forUpdate", "forShare", "forNoKeyUpdate", "forKeyShare"];

fn column_name(value: &Value) -> String {
    let name = match value {
        Value::Column(name) => name,
        Value::Text(name) => name,
        _ => return String::new(),
    };
    name.rsplit('.').next().unwrap_or_default().to_string()
}

fn drizzle_condition(value: &Value, condition: &mut Condition) {
    match value {
        Value::Equals(column, value) => condition.key.push((column.to_string(), (**value).clone())),
        Value::List(each) => each.iter().for_each(|each| drizzle_condition(each, condition)),
        other => {
            if let Some(Value::Text(column)) = other.get("$limit") {
                condition.limits.push(column.to_string());
            }
        }
    }
}

/// `'wallet.id = :id', { id }` of TypeORM.
fn named_condition(text: &str, values: Option<&Value>, condition: &mut Condition) {
    for part in text.split(" AND ").flat_map(|part| part.split(" and ")) {
        if let Some((column, name)) = part.split_once('=')
            && let Some(value) = values.and_then(|values| values.get(name.trim().trim_start_matches(':')))
        {
            let column = column.trim().rsplit('.').next().unwrap_or_default();
            condition.key.push((column.to_string(), value.clone()));
        }
    }
}

struct Query {
    condition: Condition,
    data: Value,
    writes: bool,
    single: bool,
    locks: bool,
    table: Rc<Table>,
    tx: Option<Option<usize>>,
    aliases: Vec<(String, String)>,
}

impl Machine<'_> {
    pub fn drizzle_function(&mut self, source: &str, path: &str, values: Vec<Value>) -> Value {
        let first = values.first().cloned().unwrap_or_default();
        let second = values.get(1).cloned().unwrap_or_default();
        match path {
            "eq" => Value::Equals(column_name(&first).into(), Box::new(second)),
            "and" => Value::List(Rc::new(values)),
            path if LIMITS.contains(&path) => Value::object(vec![("$limit", Value::Text(column_name(&first).into()))]),
            path if TABLES.contains(&path) => Value::Table(named_table(first.text().unwrap_or_default())),
            "drizzle" => {
                let mut database = database_of_import(source);
                if database == Database::Unknown
                    && let Some(Value::Client(client)) = values.iter().find(|v| matches!(v, Value::Client(_)))
                {
                    database = client.database;
                }
                self.client(Library::Drizzle, database)
            }
            _ => Value::Unknown,
        }
    }

    pub fn drizzle_query(&mut self, client: Rc<Client>, table: Rc<Table>, name: &str, values: Vec<Value>) -> Value {
        let mut condition = Condition::default();
        if let Some(filter) = values.first().and_then(|options| options.get("where")) {
            drizzle_condition(filter, &mut condition);
        }
        match name {
            "findFirst" => Value::Row(self.read(&client, Some(table), condition)),
            "findMany" => Value::Rows(self.read(&client, Some(table), condition)),
            _ => Value::Unknown,
        }
    }

    pub fn builder(&mut self, client: Rc<Client>, table: Rc<Table>, name: &str, values: Vec<Value>, at: u32) -> Value {
        Value::Builder(Rc::new(Builder {
            client,
            table,
            segments: vec![Rc::new(Segment {
                name: name.to_string(),
                arguments: values,
            })],
            file: self.file,
            at,
        }))
    }

    pub fn builder_client(&mut self, client: Rc<Client>, name: &str, values: Vec<Value>, at: u32) -> Value {
        let first = values.first().cloned().unwrap_or_default();
        match (client.library, name) {
            (Library::Drizzle, "execute") | (Library::Knex, "raw") => self.raw_statement(&client, &values, at),
            (Library::Drizzle, "setTransaction") => {
                if let (Some(tx), Some(level)) = (client.tx, level_in(values.first())) {
                    self.transactions[tx].level = level;
                }
                Value::Unknown
            }
            (Library::Kysely, "transaction") => self.builder(client, named_table(""), name, values, at),
            (_, "transaction") => {
                let level = level_in(values.get(1)).unwrap_or(client.level);
                self.in_transaction(&client, level, &first)
            }
            (Library::Supabase | Library::Kysely, "from" | "selectFrom" | "updateTable" | "insertInto") => {
                let table = named_table(first.text().unwrap_or_default());
                self.builder(client, table, name, values, at)
            }
            (Library::Drizzle, "select" | "selectDistinct" | "update" | "insert" | "delete") => {
                let table = match &first {
                    Value::Table(table) => table.clone(),
                    _ => named_table(""),
                };
                self.builder(client, table, name, values, at)
            }
            _ => self.unseen(name, values),
        }
    }

    pub fn chain(&mut self, builder: &Builder, name: &str, values: Vec<Value>) -> Value {
        let first = values.first().cloned().unwrap_or_default();
        let in_transaction = builder
            .segments
            .first()
            .is_some_and(|segment| segment.name == "transaction");
        if in_transaction && name == "execute" {
            let level = builder
                .segments
                .iter()
                .find(|segment| segment.name == "setIsolationLevel");
            let level = level.and_then(|segment| segment.arguments.first()).map(level_of);
            return self.in_transaction(&builder.client, level.unwrap_or(builder.client.level), &first);
        }
        let table = match (name, &first) {
            ("from", Value::Table(table)) => table.clone(),
            _ => builder.table.clone(),
        };
        let mut segments = builder.segments.clone();
        if name != "then" {
            segments.push(Rc::new(Segment {
                name: name.to_string(),
                arguments: values.clone(),
            }));
        }
        let next = Builder {
            client: builder.client.clone(),
            table,
            segments,
            file: builder.file,
            at: builder.at,
        };
        match name {
            "then" => {
                let result = self.execute(&next);
                self.plain_then(result, &first)
            }
            "execute" | "executeTakeFirst" | "executeTakeFirstOrThrow" | "getOne" | "getOneOrFail" | "getMany" => {
                self.execute(&next)
            }
            _ => Value::Builder(Rc::new(next)),
        }
    }

    fn plain_then(&mut self, result: Value, callback: &Value) -> Value {
        match callback {
            Value::Function(closure) => {
                let found = self.invoke(closure, vec![result]);
                self.settle(found)
            }
            _ => result,
        }
    }

    fn query(&mut self, builder: &Builder) -> Query {
        let library = builder.client.library;
        let mut query = Query {
            condition: Condition::default(),
            data: Value::Unknown,
            writes: false,
            single: false,
            locks: false,
            table: builder.table.clone(),
            tx: None,
            aliases: Vec::new(),
        };
        let mut inserted = Value::Unknown;
        for segment in &builder.segments {
            let first = segment.arguments.first().cloned().unwrap_or_default();
            let second = segment.arguments.get(1).cloned();
            let last = segment.arguments.last().cloned().unwrap_or_default();
            match segment.name.as_str() {
                "where" | "andWhere" => match (&first, &second) {
                    (Value::Object(_), _) if first.get("$limit").is_none() => query.condition.object(&first),
                    (Value::Text(text), _) if library == Library::TypeOrm => {
                        named_condition(text, second.as_ref(), &mut query.condition);
                    }
                    (Value::Text(_), Some(value)) if segment.arguments.len() == 2 => {
                        query.condition.add(&column_name(&first), value);
                    }
                    (Value::Text(_), Some(operator)) if matches!(operator.text(), Some("=" | "==")) => {
                        query.condition.add(&column_name(&first), &last);
                    }
                    (Value::Text(_), Some(_)) => query.condition.limits.push(column_name(&first)),
                    _ => drizzle_condition(&first, &mut query.condition),
                },
                "eq" => query.condition.add(&column_name(&first), &last),
                "match" => query.condition.object(&first),
                name if LIMITS.contains(&name) => query.condition.limits.push(column_name(&first)),
                "set" | "update" | "upsert" => {
                    let starts = segment.name == "update" && matches!(library, Library::Drizzle | Library::TypeOrm);
                    if starts {
                        query.writes = true;
                        if let Value::Table(table) = &first {
                            query.table = table.clone();
                        }
                        continue;
                    }
                    query.writes = true;
                    query.data = match (&first, second) {
                        (Value::Text(column), Some(value)) => Value::object(vec![(&**column, value)]),
                        _ => first.clone(),
                    };
                    if segment.name == "upsert" {
                        for item in items(&first) {
                            if self.parts(&item.value).is_none() {
                                query.condition.key.push((item.key.to_string(), item.value.clone()));
                            }
                        }
                    }
                }
                "values" => inserted = first,
                "onConflictDoUpdate" => {
                    query.writes = true;
                    query.data = first.get("set").cloned().unwrap_or_default();
                    if let Some(target) = first.get("target") {
                        let column = column_name(target);
                        let value = inserted.get(&column).cloned();
                        query.condition.key.extend(value.map(|value| (column, value)));
                    }
                }
                "first"
                | "single"
                | "maybeSingle"
                | "executeTakeFirst"
                | "executeTakeFirstOrThrow"
                | "getOne"
                | "getOneOrFail" => query.single = true,
                "for" => query.locks = true,
                "setLock" => query.locks = first.text().is_some_and(|mode| mode.starts_with("pessimistic")),
                name if LOCKS.contains(&name) => query.locks = true,
                "transacting" => {
                    if let Value::Client(client) = &first {
                        query.tx = Some(self.tx_of(client));
                    }
                }
                "select" => {
                    for item in items(&first) {
                        if let Value::Column(column) = &item.value {
                            query.aliases.push((item.key.to_string(), column.to_string()));
                        }
                    }
                }
                _ => {}
            }
        }
        query
    }

    pub fn execute(&mut self, builder: &Builder) -> Value {
        if builder
            .segments
            .first()
            .is_some_and(|segment| segment.name == "transaction")
        {
            return Value::Unknown;
        }
        let query = self.query(builder);
        let client = match query.tx {
            Some(tx) => match Self::with_tx(&builder.client, tx) {
                Value::Client(client) => client,
                _ => builder.client.clone(),
            },
            None => builder.client.clone(),
        };
        let key = query.condition.key.clone();
        if query.writes {
            let outer = std::mem::replace(&mut self.file, builder.file);
            let via = if client.library == Library::TypeOrm {
                Via::ModelUpdate
            } else {
                Via::Update
            };
            self.update(&client, &query.table.name, query.condition, &query.data, via);
            self.file = outer;
        }
        let condition = Condition {
            key,
            limits: Vec::new(),
        };
        let row = self.read(&client, Some(query.table), condition);
        self.rows[row].aliases = query.aliases;
        if query.locks && !query.writes {
            self.lock(row);
        }
        let found = if query.single {
            Value::Row(row)
        } else {
            Value::Rows(row)
        };
        match client.library {
            Library::Supabase => Value::object(vec![("data", found), ("error", Value::Unknown)]),
            _ => found,
        }
    }
}
