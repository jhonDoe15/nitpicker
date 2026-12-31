//! SQL that the code writes itself, through `pg`, `mysql2`, `postgres` or a raw query of Prisma.
use super::clients::{Condition, transactions::level_named};
use crate::typescript::lost_updates::eval::Machine;
use crate::typescript::lost_updates::eval::access::named_table;
use crate::typescript::lost_updates::judge::Via;
use crate::typescript::lost_updates::project::databases::Database;
use crate::typescript::lost_updates::value::{Client, Item, Level, Library, Value};
use regex::Regex;
use std::rc::Rc;
use std::sync::LazyLock;

static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| Regex::new("\u{1}|\\$(\\d+)|\\?").expect("valid"));
static READ: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?is)^select\b.*?\bfrom\s+["`]?(\w+)["`]?(.*)$"#).expect("valid"));
static UPDATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)^update\s+["`]?(\w+)["`]?\s+set\s+(.*?)(?:\s+where\s+(.*?))?(?:\s+returning\b.*)?$"#)
        .expect("valid")
});
static COMPARISON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^\s*["`]?(?:\w+\.)?(\w+)["`]?\s*(=|>=|<=|>|<)\s*#(\d+)\s*$"#).expect("valid"));
static WHERE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)\bwhere\s+(.*?)(?:\s+(?:for\s+(?:no\s+key\s+)?(?:update|share)|order\s+by|limit)\b.*)?$")
        .expect("valid")
});

/// The statement with `#n` where the value `n` is put in.
fn numbered(text: &str) -> String {
    let mut next = 0;
    let replaced = PLACEHOLDER.replace_all(text, |found: &regex::Captures| match found.get(1) {
        Some(number) => format!("#{}", number.as_str().parse::<usize>().unwrap_or(1) - 1),
        None => {
            next += 1;
            format!("#{}", next - 1)
        }
    });
    replaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn condition(text: &str, values: &[Value]) -> Condition {
    let mut found = Condition::default();
    for part in text.split(" AND ").flat_map(|part| part.split(" and ")) {
        let Some(captured) = COMPARISON.captures(part) else {
            continue;
        };
        let value = captured[3].parse::<usize>().ok().and_then(|at| values.get(at));
        let column = captured[1].to_string();
        match value {
            Some(value) if &captured[2] == "=" => found.key.push((column, value.clone())),
            _ => found.limits.push(column),
        }
    }
    found
}

fn assignments(text: &str) -> Vec<(&str, &str)> {
    let (mut depth, mut from, mut found) = (0, 0, Vec::new());
    for (at, c) in text.char_indices().chain([(text.len(), ',')]) {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                if let Some((column, value)) = text[from..at].split_once('=') {
                    found.push((column.trim().trim_matches(['"', '`']), value.trim()));
                }
                from = at + 1;
            }
            _ => {}
        }
    }
    found
}

impl Machine<'_> {
    pub fn statement_of(&mut self, client: &Rc<Client>, text: &str, values: &[Value], at: u32) -> Value {
        let statement = numbered(text);
        let lower = statement.to_lowercase();
        if lower.contains("pg_advisory") || lower.contains("get_lock(") || lower.starts_with("lock table") {
            self.locked += 1;
            return Value::Unknown;
        }
        if lower.starts_with("begin") || lower.starts_with("start transaction") {
            let level = match lower.split_once("isolation level ") {
                _ if client.pooled => Level::Unseen,
                Some((_, level)) => level_named(level.split(" read write").next().unwrap_or_default()),
                None => client.level,
            };
            let tx = self.begin(level);
            self.open.insert(client.id, tx);
            return Value::Unknown;
        }
        if lower.starts_with("set transaction") {
            let level = lower
                .split_once("isolation level ")
                .map(|(_, level)| level_named(level));
            if let (Some(level), Some(tx)) = (level, self.tx_of(client)) {
                self.transactions[tx].level = level;
            }
            return Value::Unknown;
        }
        if lower.starts_with("commit") || lower.starts_with("rollback") {
            self.open.remove(&client.id);
            return Value::Unknown;
        }
        if let Some(found) = UPDATE.captures(&statement) {
            let table = found[1].to_string();
            let filter = found.get(3).map_or("", |filter| filter.as_str());
            let data: Vec<Item> = assignments(&found[2])
                .into_iter()
                .filter_map(|(column, value)| {
                    let index: usize = value.strip_prefix('#')?.parse().ok()?;
                    Some(Item {
                        key: column.into(),
                        value: values.get(index)?.clone(),
                        at,
                    })
                })
                .collect();
            let data = Value::Object(Rc::new(data));
            self.update(client, &table, condition(filter, values), &data, Via::Update);
            return Value::Unknown;
        }
        let Some(found) = READ.captures(&statement) else {
            return Value::Unknown;
        };
        let filter = WHERE.captures(&found[2]).map_or_default(|filter| filter[1].to_string());
        let locks = lower.contains("for update") || lower.contains("for share") || lower.contains("for no key update");
        let table = Some(named_table(&found[1]));
        let row = self.read(client, table, condition(&filter, values));
        if locks {
            self.lock(row);
        }
        Value::Rows(row)
    }

    /// Runs the SQL that is handed to a method of another library.
    pub fn raw_statement(&mut self, client: &Rc<Client>, values: &[Value], at: u32) -> Value {
        match values.first() {
            Some(Value::Sql(text, holes)) => self.statement_of(client, text, holes, at),
            Some(Value::Text(text)) => {
                let given = values.get(1);
                let given = given.map(|options| options.get("replacements").unwrap_or(options));
                let parameters = match given {
                    Some(Value::List(parameters)) => parameters.to_vec(),
                    _ => Vec::new(),
                };
                self.statement_of(client, text, &parameters, at)
            }
            _ => Value::Unknown,
        }
    }

    pub fn sql_client(&mut self, client: Rc<Client>, name: &str, values: Vec<Value>, at: u32) -> Value {
        let first = values.first().cloned().unwrap_or_default();
        match name {
            "query" | "execute" => {
                let (text, parameters) = match &first {
                    Value::Text(text) => (text.to_string(), values.get(1).cloned()),
                    Value::Sql(text, holes) => (text.to_string(), Some(Value::List(holes.clone()))),
                    _ => return Value::Unknown,
                };
                let parameters = match parameters {
                    Some(Value::List(parameters)) => parameters.to_vec(),
                    _ => Vec::new(),
                };
                let rows = self.statement_of(&client, &text, &parameters, at);
                if client.database == Database::Postgres {
                    Value::object(vec![("rows", rows)])
                } else {
                    Value::List(Rc::new(vec![rows, Value::Unknown]))
                }
            }
            "connect" | "getConnection" | "reserve" => match self.client(Library::Sql, client.database) {
                Value::Client(connection) => Value::Client(Rc::new(Client {
                    level: client.level,
                    ..(*connection).clone()
                })),
                other => other,
            },
            "beginTransaction" => {
                let tx = self.begin(client.level);
                self.open.insert(client.id, tx);
                Value::Unknown
            }
            "commit" | "rollback" => {
                self.open.remove(&client.id);
                Value::Unknown
            }
            "begin" => self.in_transaction(&client, client.level, &first),
            _ => self.unseen(name, values),
        }
    }
}
