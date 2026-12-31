//! TypeORM, Sequelize and MikroORM: rows are objects that are changed and written back.
use super::clients::{Condition, items, transactions::level_in, transactions::level_of};
use crate::typescript::lost_updates::eval::Machine;
use crate::typescript::lost_updates::eval::access::named_table;
use crate::typescript::lost_updates::judge::Via;
use crate::typescript::lost_updates::value::{Client, Level, Library, Table, Value};
use std::rc::Rc;

fn client_tx(value: Option<&Value>) -> Option<usize> {
    match value? {
        Value::Client(client) => client.tx,
        _ => None,
    }
}

fn takes_lock(options: Option<&Value>) -> bool {
    let lock = options.and_then(|options| options.get("lock").or_else(|| options.get("lockMode")));
    match lock {
        None | Some(Value::Unknown | Value::Bool(false) | Value::Number(_)) => false,
        Some(value) => match value.get("mode") {
            Some(mode) => mode.text().is_some_and(|mode| mode.starts_with("pessimistic")),
            None => !matches!(value, Value::Package(_, path) if path.contains("OPTIMISTIC")),
        },
    }
}

impl Machine<'_> {
    pub fn typeorm_client(&mut self, client: Rc<Client>, name: &str, mut values: Vec<Value>, at: u32) -> Value {
        let first = values.first().cloned().unwrap_or_default();
        match name {
            "getRepository" => match self.entity_table(&first) {
                Some(table) => Value::Handle(client, table),
                None => Value::Unknown,
            },
            "transaction" => {
                let level = first.text().map(|_| level_of(&first)).unwrap_or(client.level);
                let callback = values.pop().unwrap_or_default();
                self.in_transaction(&client, level, &callback)
            }
            "createQueryRunner" => {
                let found = self.client(Library::TypeOrm, client.database);
                found
            }
            "startTransaction" => {
                let level = values.first().map_or(client.level, level_of);
                let tx = self.begin(level);
                self.open.insert(client.id, tx);
                Value::Unknown
            }
            "commitTransaction" | "rollbackTransaction" => {
                self.open.remove(&client.id);
                Value::Unknown
            }
            "createQueryBuilder" => match self.entity_table(&first) {
                Some(table) => self.builder(client, table, name, values, at),
                None => self.builder(client, named_table(""), name, values, at),
            },
            "save" => self.entity_save(&client, values.pop().unwrap_or_default(), at),
            _ => {
                let Some(table) = self.entity_table(&first) else {
                    return Value::Unknown;
                };
                values.remove(0);
                self.repository(client, table, name, values, at)
            }
        }
    }

    pub fn repository(
        &mut self,
        client: Rc<Client>,
        table: Rc<Table>,
        name: &str,
        values: Vec<Value>,
        at: u32,
    ) -> Value {
        let first = values.first().cloned().unwrap_or_default();
        match name {
            "findOne" | "findOneOrFail" | "find" | "findOneBy" | "findOneByOrFail" | "findBy" => {
                let by = name.contains("By");
                let filter = if by { Some(&first) } else { first.get("where") };
                let mut condition = Condition::default();
                if let Some(filter) = filter {
                    condition.object(filter);
                }
                let row = self.read(&client, Some(table), condition);
                if !by && takes_lock(Some(&first)) {
                    self.lock(row);
                }
                let mode = first.get("lock").and_then(|lock| lock.get("mode"));
                self.rows[row].optimistic = mode.and_then(Value::text) == Some("optimistic");
                if matches!(name, "find" | "findBy") {
                    Value::Rows(row)
                } else {
                    Value::Row(row)
                }
            }
            "save" => self.entity_save(&client, first, at),
            "update" => {
                let data = values.get(1).cloned().unwrap_or_default();
                self.update(&client, &table.name, Condition::id(first), &data, Via::ModelUpdate);
                Value::Unknown
            }
            "createQueryBuilder" => self.builder(client, table, name, values, at),
            "create" => first,
            _ => Value::Unknown,
        }
    }

    /// `save` of a repository or manager: the row itself, a copy of it, or an object with its id.
    fn entity_save(&mut self, client: &Rc<Client>, value: Value, at: u32) -> Value {
        let tx = self.tx_of(client);
        match &value {
            Value::Row(row) | Value::Rows(row) => self.save(*row, tx, Vec::new()),
            Value::List(each) => {
                for each in each.iter() {
                    self.entity_save(client, each.clone(), at);
                }
            }
            Value::Object(_) => {
                let spread = items(&value).iter().find_map(|item| match item.value {
                    Value::Row(row) if &*item.key == "..." => Some(row),
                    _ => None,
                });
                let columns = self.columns(&value);
                if let Some(row) = spread {
                    self.save(row, tx, columns);
                } else if let Some(id) = value.get("id").cloned() {
                    let condition = Condition::id(id);
                    self.update(client, "", condition, &value, Via::Update);
                }
            }
            _ => {}
        }
        value
    }

    pub fn sequelize_client(&mut self, client: Rc<Client>, name: &str, values: Vec<Value>) -> Value {
        match name {
            "define" => self.defined_model(client, &values),
            "transaction" => {
                let level = level_in(values.first()).unwrap_or(client.level);
                match values.iter().find(|value| matches!(value, Value::Function(_))) {
                    Some(callback) => self.in_transaction(&client, level, callback),
                    None => {
                        let tx = self.begin(level);
                        Self::with_tx(&client, Some(tx))
                    }
                }
            }
            "literal" | "fn" | "col" => Value::Unknown,
            _ => self.unseen(name, values),
        }
    }

    /// The transaction an option names, else the one the library finds by itself.
    fn option_tx(&self, client: &Client, options: Option<&Value>) -> Option<usize> {
        let ambient = self
            .ambient
            .filter(|_| self.ambient_libraries.contains(&client.library));
        client_tx(options.and_then(|options| options.get("transaction"))).or(ambient)
    }

    pub fn model(&mut self, client: Rc<Client>, table: Rc<Table>, name: &str, values: Vec<Value>) -> Value {
        let first = values.first().cloned().unwrap_or_default();
        let second = values.get(1).cloned();
        match name {
            "findByPk" | "findOne" | "findAll" => {
                let (condition, options) = if name == "findByPk" {
                    (Condition::id(first), second)
                } else {
                    let filter = first.get("where").map(Condition::of).unwrap_or_default();
                    (filter, Some(first))
                };
                let row = self.read(&client, Some(table), condition);
                self.rows[row].tx = self.option_tx(&client, options.as_ref());
                if takes_lock(options.as_ref()) {
                    self.lock(row);
                }
                if name == "findAll" {
                    Value::Rows(row)
                } else {
                    Value::Row(row)
                }
            }
            "create" | "build" => self.fresh(&client, Some(table)),
            "update" => {
                let condition = second.as_ref().and_then(|options| options.get("where"));
                let condition = condition.map(Condition::of).unwrap_or_default();
                let tx = self.option_tx(&client, second.as_ref());
                if let Value::Client(client) = Self::with_tx(&client, tx) {
                    self.update(&client, &table.name, condition, &first, Via::ModelUpdate);
                }
                Value::Unknown
            }
            _ => Value::Unknown,
        }
    }

    pub fn instance_update(&mut self, row: usize, values: &[Value]) -> Value {
        let client = self.rows[row].client.clone();
        let tx = self.option_tx(&client, values.get(1));
        let data = values.first().cloned().unwrap_or_default();
        let columns = self.columns(&data);
        self.save(row, tx, columns);
        Value::Row(row)
    }

    /// `row.save()`.
    pub fn row_save(&mut self, row: usize, options: Option<&Value>) -> Value {
        let client = self.rows[row].client.clone();
        let tx = match client.library {
            Library::Sequelize => self.option_tx(&client, options),
            Library::Mongoose => match options.and_then(|options| options.get("session")) {
                Some(Value::Client(session)) => self.tx_of(session),
                _ => self.rows[row].tx.or_else(|| self.tx_of(&client)),
            },
            _ => self.tx_of(&client),
        };
        self.save(row, tx, Vec::new());
        Value::Row(row)
    }

    /// `row.reload({ lock })` reads the row again and keeps it.
    pub fn reload_locked(&mut self, row: usize, options: Option<&Value>) -> Value {
        if takes_lock(options) {
            let client = self.rows[row].client.clone();
            self.rows[row].tx = self.option_tx(&client, options);
            self.lock(row);
        }
        Value::Row(row)
    }

    /// `em.lock(row, mode)` locks what `em.refresh(row)` then reads again.
    fn mikro_lock(&mut self, name: &str, entity: &Value, options: Option<&Value>) -> Value {
        if let Value::Row(row) = *entity {
            if name == "lock" {
                self.rows[row].lock_requested = true;
            } else if self.rows[row].lock_requested || takes_lock(options) {
                let client = self.rows[row].client.clone();
                self.rows[row].tx = self.tx_of(&client);
                self.lock(row);
            }
        }
        Value::Unknown
    }

    fn flush(&mut self, client: &Client) {
        let tx = self.tx_of(client);
        for row in 0..self.rows.len() {
            let read = &self.rows[row];
            if read.client.id == client.id && read.parent.is_none() {
                self.save(row, tx.or(self.rows[row].tx), Vec::new());
            }
        }
    }

    pub fn mikro_client(&mut self, client: Rc<Client>, name: &str, values: Vec<Value>) -> Value {
        let first = values.first().cloned().unwrap_or_default();
        let second = values.get(1).cloned().unwrap_or_default();
        match name {
            "fork" => self.client(Library::Mikro, client.database),
            "lock" | "refresh" => self.mikro_lock(name, &first, values.get(1)),
            "findOne" | "findOneOrFail" | "find" => {
                let Some(table) = self.entity_table(&first) else {
                    return Value::Unknown;
                };
                let row = self.read(&client, Some(table), Condition::id(second));
                if takes_lock(values.get(2)) {
                    self.lock(row);
                }
                if name == "find" {
                    Value::Rows(row)
                } else {
                    Value::Row(row)
                }
            }
            "flush" | "persistAndFlush" => {
                self.flush(&client);
                Value::Unknown
            }
            "nativeUpdate" => {
                if let Some(table) = self.entity_table(&first) {
                    let data = values.get(2).cloned().unwrap_or_default();
                    self.update(&client, &table.name, Condition::id(second), &data, Via::ModelUpdate);
                }
                Value::Unknown
            }
            "transactional" => {
                let level = level_in(Some(&second)).unwrap_or(Level::Default);
                let tx = self.begin(level);
                let Value::Client(inner) = self.client(Library::Mikro, client.database) else {
                    return Value::Unknown;
                };
                let inner = Rc::new(Client {
                    tx: Some(tx),
                    ..(*inner).clone()
                });
                let found = self.within(tx, &first, vec![Value::Client(inner.clone())]);
                self.flush(&inner);
                found
            }
            "getRepository" => match self.entity_table(&first) {
                Some(table) => Value::Handle(client, table),
                None => Value::Unknown,
            },
            _ => Value::Unknown,
        }
    }
}
