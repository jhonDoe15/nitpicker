//! Which library a method belongs to, by what it is called on.
use crate::typescript::lost_updates::eval::Machine;
use crate::typescript::lost_updates::eval::access::named_table;
use crate::typescript::lost_updates::ir::Node;
use crate::typescript::lost_updates::value::{Builder, Client, Level, Library, Table, Value};
use std::rc::Rc;

impl Machine<'_> {
    pub fn client_member(&mut self, client: Rc<Client>, name: &str) -> Value {
        match (client.library, name) {
            (Library::Prisma, name) if !name.starts_with('$') => Value::Handle(client, named_table(name)),
            (Library::Drizzle, "query") => Value::Client(client),
            (Library::Drizzle, name) => Value::Handle(client, named_table(name)),
            (Library::Mikro, "em") | (Library::TypeOrm, "manager") => Value::Client(client),
            (Library::Sequelize, "LOCK") => Value::object(vec![
                ("UPDATE", Value::Bool(true)),
                ("SHARE", Value::Bool(true)),
                ("NO_KEY_UPDATE", Value::Bool(true)),
                ("KEY_SHARE", Value::Bool(true)),
            ]),
            _ => Value::Unknown,
        }
    }

    pub fn client_call(&mut self, client: Rc<Client>, values: Vec<Value>, at: u32) -> Value {
        match client.library {
            Library::Knex => {
                let table = values.first().and_then(Value::text).unwrap_or_default();
                Value::Builder(Rc::new(Builder {
                    table: named_table(table),
                    client,
                    segments: Vec::new(),
                    file: self.file,
                    at,
                }))
            }
            _ => Value::Unknown,
        }
    }

    pub fn client_method(&mut self, client: Rc<Client>, name: &str, values: Vec<Value>, at: u32) -> Value {
        match client.library {
            Library::Prisma => self.prisma_client(client, name, values, at),
            Library::Drizzle | Library::Knex | Library::Kysely | Library::Supabase => {
                self.builder_client(client, name, values, at)
            }
            Library::TypeOrm => self.typeorm_client(client, name, values, at),
            Library::Sequelize if name == "query" => {
                let given = values.get(1).and_then(|options| options.get("transaction"));
                let tx = match given {
                    Some(Value::Client(transaction)) => transaction.tx,
                    _ => self.tx_of(&client),
                };
                let client = Rc::new(Client {
                    tx,
                    ..(*client).clone()
                });
                self.raw_statement(&client, &values, at)
            }
            Library::Sequelize => self.sequelize_client(client, name, values),
            Library::Mikro => self.mikro_client(client, name, values),
            Library::Mongoose | Library::Mongo => self.document_client(client, name, values),
            Library::Firestore => self.firestore_client(client, name, values),
            Library::Sql => self.sql_client(client, name, values, at),
        }
    }

    pub fn handle_method(
        &mut self,
        client: Rc<Client>,
        table: Rc<Table>,
        name: &str,
        values: Vec<Value>,
        at: u32,
    ) -> Value {
        match client.library {
            Library::Prisma => self.prisma_method(client, table, name, values),
            Library::Drizzle => self.drizzle_query(client, table, name, values),
            Library::TypeOrm => self.repository(client, table, name, values, at),
            Library::Sequelize => self.model(client, table, name, values),
            Library::Mongoose | Library::Mongo => self.collection(client, table, name, values),
            _ => self.unseen(name, values),
        }
    }

    pub fn row_method(&mut self, row: usize, object: &Node, name: &str, values: Vec<Value>, at: u32) -> Value {
        let table = self.rows[row].table.clone();
        if let Some((file, class)) = table.and_then(|table| table.class)
            && let Some(class) = self.class_at(file, class)
            && let Some(mut method) = self.method_of(file, &class, name)
        {
            method.this = Value::Row(row);
            let outer = self.site;
            self.site = outer.or(Some((self.file, at)));
            let found = self.invoke(&method, values);
            self.site = outer;
            return found;
        }
        let library = self.rows[row].client.library;
        match (name, library) {
            ("save", _) => self.row_save(row, values.first()),
            ("update", Library::Sequelize) => self.instance_update(row, &values),
            ("reload", Library::Sequelize) => self.reload_locked(row, values.first()),
            ("lean", _) => {
                self.rows[row].saveable = false;
                Value::Row(row)
            }
            ("session", Library::Mongoose) => {
                if let Some(Value::Client(session)) = values.first() {
                    self.rows[row].tx = self.tx_of(session);
                }
                Value::Row(row)
            }
            ("data" | "populate" | "exec" | "select" | "sort" | "orFail" | "toObject", _) => Value::Row(row),
            _ => self.value_method(Value::Row(row), object, name, values, at),
        }
    }

    /// Methods of numbers and lists.
    pub fn value_method(&mut self, value: Value, _object: &Node, name: &str, values: Vec<Value>, _at: u32) -> Value {
        let argument = values.first().cloned().unwrap_or_default();
        let operator = match name {
            "plus" | "add" => Some("+"),
            "minus" | "sub" => Some("-"),
            "times" | "mul" | "multipliedBy" => Some("*"),
            "div" | "dividedBy" => Some("/"),
            _ => None,
        };
        if let Some(operator) = operator
            && self.parts(&value).is_some()
        {
            return self.binary(operator, value, argument);
        }
        match name {
            "toFixed" | "toNumber" | "toString" | "valueOf" | "toDecimalPlaces" => value,
            "push" | "splice" => {
                if name == "splice"
                    && let Value::Field(row, ..) = value
                {
                    self.rows[row].replaced_list = true;
                }
                Value::Unknown
            }
            "map" | "forEach" | "flatMap" | "filter" | "find" | "findLast" | "some" | "every" | "reduce" => {
                let element = self.element(&value);
                let result = match &argument {
                    Value::Function(closure) => {
                        let first = if name == "reduce" {
                            Value::Unknown
                        } else {
                            element.clone()
                        };
                        let second = if name == "reduce" {
                            element.clone()
                        } else {
                            Value::Unknown
                        };
                        let found = self.invoke(closure, vec![first, second]);
                        self.settle(found)
                    }
                    _ => Value::Unknown,
                };
                match name {
                    "find" | "findLast" => element,
                    "filter" => Value::List(Rc::new(vec![element])),
                    "map" | "flatMap" => Value::List(Rc::new(vec![result])),
                    _ => Value::Unknown,
                }
            }
            "data" | "at" => self.element(&value),
            "then" => match &argument {
                Value::Function(closure) => {
                    let found = self.invoke(closure, vec![value]);
                    self.settle(found)
                }
                _ => value,
            },
            _ if matches!(value, Value::Input(_)) => self.unseen(name, values),
            _ => Value::Unknown,
        }
    }

    pub fn client(
        &mut self,
        library: Library,
        database: crate::typescript::lost_updates::project::databases::Database,
    ) -> Value {
        self.connections += 1;
        Value::Client(Rc::new(Client {
            library,
            database,
            tx: None,
            level: Level::Default,
            id: self.connections,
            pooled: false,
            versioned: false,
        }))
    }
}
