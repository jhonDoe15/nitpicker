//! Members, elements and patterns.
use super::Machine;
use crate::typescript::lost_updates::ir::{Function, Kind, Node, Pattern};
use crate::typescript::lost_updates::project::databases::Database;
use crate::typescript::lost_updates::value::rows::Row;
use crate::typescript::lost_updates::value::{Client, Library, Table, Value};
use std::rc::Rc;

pub fn named_table(name: &str) -> Rc<Table> {
    Rc::new(Table {
        name: name.to_string(),
        ..Table::default()
    })
}

/// The name a number goes by: `post.likes` for a member of a plain name, else the column alone.
fn shown(object: &Node, name: &str) -> String {
    match &object.kind {
        Kind::Name(owner) | Kind::Member(_, owner) => format!("{owner}.{name}"),
        _ => name.to_string(),
    }
}

impl Machine<'_> {
    /// Arguments that stand for whatever a caller gives.
    pub fn inputs(&mut self, function: &Function, name: &str) -> Vec<Value> {
        let inputs = function
            .params
            .iter()
            .enumerate()
            .map(|(index, param)| match &param.pattern {
                Pattern::Name(param) => Value::Input(param.as_str().into()),
                _ => Value::Input(format!("{name}{index}").into()),
            });
        inputs.collect()
    }

    pub fn new_row(&mut self, row: Row) -> usize {
        self.rows.push(row);
        self.rows.len() - 1
    }

    /// The row a value stands for, also one that is reached through a relation.
    pub fn as_row(&mut self, value: &Value) -> Option<usize> {
        match value {
            Value::Row(row) | Value::Rows(row) => Some(*row),
            Value::Field(owner, name, _) => Some(self.child(*owner, name)),
            _ => None,
        }
    }

    fn child(&mut self, owner: usize, name: &str) -> usize {
        let known = self.rows.iter().position(|row| {
            row.parent
                .as_ref()
                .is_some_and(|(parent, named)| *parent == owner && named == name)
        });
        if let Some(known) = known {
            return known;
        }
        let parent = &self.rows[owner];
        let mut row = Row::new(parent.client.clone());
        (row.tx, row.lock, row.saveable, row.session) = (parent.tx, parent.lock, parent.saveable, parent.session);
        row.parent = Some((owner, name.to_string()));
        self.new_row(row)
    }

    fn field(&mut self, row: usize, name: &str, shown: String) -> Value {
        if let Some(change) = self.rows[row].changes.get(name) {
            return change.value.clone();
        }
        let aliases = &self.rows[row].aliases;
        let column = aliases.iter().find(|(alias, _)| alias == name);
        let column = column.map_or(name, |(_, column)| column.as_str()).to_string();
        Value::Field(row, column.into(), shown.into())
    }

    pub fn member(&mut self, value: Value, name: &str, object: &Node) -> Value {
        match value {
            Value::Object(_) => value.get(name).cloned().unwrap_or_default(),
            Value::Row(row) => self.field(row, name, shown(object, name)),
            Value::Rows(_) | Value::List(_) if name == "length" => Value::Unknown,
            Value::Rows(row) => self.field(row, name, shown(object, name)),
            Value::Field(..) if name == "length" => Value::Unknown,
            Value::Field(..) => {
                let row = self.as_row(&value).unwrap_or_default();
                self.field(row, name, shown(object, name))
            }
            Value::Input(path) => {
                if name == "user" && matches!(&*path, "req" | "request") {
                    return self.signed_in();
                }
                Value::Input(format!("{path}.{name}").into())
            }
            Value::Package(source, path) => {
                let path = if &*path == "*" || &*path == "default" {
                    name.to_string()
                } else {
                    format!("{path}.{name}")
                };
                Value::Package(source, path.into())
            }
            Value::Client(client) => self.client_member(client, name),
            Value::Instance(file, class) => self.property(file, &class, name),
            Value::Handle(client, _) if client.library == Library::Drizzle => Value::Handle(client, named_table(name)),
            Value::Table(_) => Value::Column(name.into()),
            _ => Value::Unknown,
        }
    }

    /// `req.user` is a row where a model of users is declared.
    fn signed_in(&mut self) -> Value {
        if let Some(row) = self.user {
            return Value::Row(row);
        }
        match self.model_named("User") {
            Value::Handle(client, table) if client.library == Library::Mongoose => {
                let mut row = Row::new(client);
                row.table = Some(table);
                row.session = true;
                let row = self.new_row(row);
                self.user = Some(row);
                Value::Row(row)
            }
            _ => Value::Input("req.user".into()),
        }
    }

    /// The database of the Prisma schema that stands nearest to the current file.
    pub fn prisma_database(&self) -> Database {
        self.project
            .settings
            .prisma_for(&self.project.sources[self.file].relative)
    }

    /// The session that a call such as `auth()` loads before the handler.
    pub fn session(&mut self) -> Value {
        let client = Rc::new(Client {
            library: Library::Prisma,
            database: self.prisma_database(),
            tx: None,
            level: Default::default(),
            id: 0,
            pooled: false,
            versioned: false,
        });
        let mut row = Row::new(client);
        row.session = true;
        Value::Row(self.new_row(row))
    }

    pub fn index(&mut self, value: Value, index: &Value, position: &str, object: &Node) -> Value {
        match value {
            Value::Row(row) => match index {
                Value::Text(name) => self.field(row, name, shown(object, name)),
                _ => Value::Row(row),
            },
            Value::Rows(row) => match index {
                Value::Text(name) => self.field(row, name, shown(object, name)),
                _ => Value::Row(self.at_position(row, position)),
            },
            Value::Field(..) => {
                let row = self.as_row(&value).unwrap_or_default();
                Value::Row(self.at_position(row, position))
            }
            Value::List(items) => match index {
                Value::Number(at) => items.get(*at as usize).cloned().unwrap_or_default(),
                _ => Value::Unknown,
            },
            Value::Object(_) => index.text().and_then(|key| value.get(key).cloned()).unwrap_or_default(),
            Value::Input(path) => Value::Input(format!("{path}[{position}]").into()),
            _ => Value::Unknown,
        }
    }

    /// The entry of a list at a position; the first one stands for the list.
    fn at_position(&mut self, list: usize, position: &str) -> usize {
        if position == "0" {
            list
        } else {
            self.child(list, &format!("[{position}]"))
        }
    }

    /// One element of what a loop or an array method goes over.
    pub fn element(&mut self, value: &Value) -> Value {
        match value {
            Value::Rows(row) | Value::Row(row) => Value::Row(*row),
            Value::Field(..) => Value::Row(self.as_row(value).unwrap_or_default()),
            Value::List(items) => items.first().cloned().unwrap_or_default(),
            Value::Input(path) => Value::Input(format!("{path}[]").into()),
            _ => Value::Unknown,
        }
    }

    pub fn bind(&mut self, pattern: &Pattern, value: Value) {
        match pattern {
            Pattern::Name(name) => {
                if let Some(scope) = self.scopes.last_mut() {
                    scope.insert(name.clone(), value);
                }
            }
            Pattern::Object(fields, rest) => {
                for (key, inner) in fields {
                    let found = match &value {
                        Value::Row(row) | Value::Rows(row) => self.field(*row, key, key.clone()),
                        other => {
                            let none = Node {
                                at: 0,
                                kind: Kind::Unknown,
                            };
                            self.member(other.clone(), key, &none)
                        }
                    };
                    self.bind(inner, found);
                }
                if let Some(rest) = rest {
                    self.bind(&Pattern::Name(rest.clone()), value);
                }
            }
            Pattern::Array(items) => {
                for (at, inner) in items.iter().enumerate() {
                    let Some(inner) = inner else { continue };
                    let found = match &value {
                        Value::List(values) => values.get(at).cloned().unwrap_or_default(),
                        other => self.element(&other.clone()),
                    };
                    self.bind(inner, found);
                }
            }
        }
    }
}
