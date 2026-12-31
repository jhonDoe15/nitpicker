//! Mongoose, the MongoDB driver and Firestore.
use super::clients::Condition;
use crate::typescript::lost_updates::eval::Machine;
use crate::typescript::lost_updates::eval::access::named_table;
use crate::typescript::lost_updates::judge::Via;
use crate::typescript::lost_updates::project::databases::Database;
use crate::typescript::lost_updates::value::{Client, Library, Table, Value};
use std::rc::Rc;

/// What an update sets: `$set` and plain fields; `$inc` and the like are sums of the database.
fn set_fields(update: &Value) -> Value {
    if let Some(set) = update.get("$set") {
        return set.clone();
    }
    update.clone()
}

impl Machine<'_> {
    fn session_client(&self, client: &Rc<Client>, options: Option<&Value>) -> Rc<Client> {
        match options.and_then(|options| options.get("session")) {
            Some(Value::Client(session)) => Rc::new(Client {
                tx: self.tx_of(session),
                ..(**client).clone()
            }),
            _ => client.clone(),
        }
    }

    pub fn collection(&mut self, client: Rc<Client>, table: Rc<Table>, name: &str, values: Vec<Value>) -> Value {
        let first = values.first().cloned().unwrap_or_default();
        let second = values.get(1).cloned().unwrap_or_default();
        let by_id = |id: Value| Condition {
            key: vec![("_id".to_string(), id)],
            limits: Vec::new(),
        };
        let reader = self.session_client(&client, values.get(2));
        match name {
            "findById" => Value::Row(self.read(&reader, Some(table), by_id(first))),
            "findOne" => Value::Row(self.read(&reader, Some(table), Condition::of(&first))),
            "find" => Value::Rows(self.read(&reader, Some(table), Condition::of(&first))),
            "create" | "insertOne" => self.fresh(&client, Some(table)),
            "updateOne" | "updateMany" | "findOneAndUpdate" | "findByIdAndUpdate" => {
                let condition = if name == "findByIdAndUpdate" {
                    by_id(first)
                } else {
                    Condition::of(&first)
                };
                let key = condition.key.clone();
                let client = self.session_client(&client, values.get(2));
                self.update(&client, &table.name, condition, &set_fields(&second), Via::ModelUpdate);
                let read = Condition {
                    key,
                    limits: Vec::new(),
                };
                Value::Row(self.read(&client, Some(table), read))
            }
            _ => Value::Unknown,
        }
    }

    pub fn document_client(&mut self, client: Rc<Client>, name: &str, values: Vec<Value>) -> Value {
        let first = values.first().cloned().unwrap_or_default();
        match name {
            "db" => Value::Client(client),
            "collection" => Value::Handle(client, named_table(first.text().unwrap_or_default())),
            "withTransaction" | "transaction" => {
                let tx = self.begin(Default::default());
                self.open.insert(client.id, tx);
                let found = self.within(tx, &first, vec![Value::Client(client.clone())]);
                self.open.remove(&client.id);
                found
            }
            "startTransaction" => {
                let tx = self.begin(Default::default());
                self.open.insert(client.id, tx);
                Value::Unknown
            }
            "commitTransaction" | "abortTransaction" => {
                self.open.remove(&client.id);
                Value::Unknown
            }
            _ => self.unseen(name, values),
        }
    }

    fn firestore_read(&mut self, client: &Rc<Client>, document: &Value) -> Value {
        let Value::Document(_, path) = document else {
            return Value::Unknown;
        };
        let table = path.first().and_then(Value::text).map(named_table);
        let condition = Condition {
            key: vec![("ref".to_string(), document.clone())],
            limits: Vec::new(),
        };
        Value::Row(self.read(client, table, condition))
    }

    fn firestore_write(&mut self, client: &Rc<Client>, document: &Value, data: &Value) {
        let Value::Document(_, path) = document else {
            return;
        };
        let table = path.first().and_then(Value::text).unwrap_or_default().to_string();
        let condition = Condition {
            key: vec![("ref".to_string(), document.clone())],
            limits: Vec::new(),
        };
        self.update(client, &table, condition, data, Via::Update);
    }

    pub fn firestore_client(&mut self, client: Rc<Client>, name: &str, values: Vec<Value>) -> Value {
        let first = values.first().cloned().unwrap_or_default();
        match name {
            "collection" | "doc" => Value::Document(client, Rc::new(values)),
            "runTransaction" => self.in_transaction(&client, Default::default(), &first),
            "get" => self.firestore_read(&client, &first),
            "update" | "set" => {
                let data = values.get(1).cloned().unwrap_or_default();
                self.firestore_write(&client, &first, &data);
                Value::Unknown
            }
            _ => Value::Unknown,
        }
    }

    /// The functions of the modular API.
    pub fn firestore_function(&mut self, name: &str, values: Vec<Value>) -> Value {
        let first = values.first().cloned().unwrap_or_default();
        let second = values.get(1).cloned().unwrap_or_default();
        match name {
            "doc" | "collection" => match first {
                Value::Client(client) => Value::Document(client, Rc::new(values[1..].to_vec())),
                Value::Document(client, path) => {
                    let mut path = path.to_vec();
                    path.extend_from_slice(&values[1..]);
                    Value::Document(client, Rc::new(path))
                }
                _ => Value::Unknown,
            },
            "getDoc" => match &first {
                Value::Document(client, _) => self.firestore_read(client, &first),
                _ => Value::Unknown,
            },
            "updateDoc" | "setDoc" => {
                if let Value::Document(client, _) = &first {
                    self.firestore_write(client, &first, &second);
                }
                Value::Unknown
            }
            "runTransaction" => match self.client(Library::Firestore, Database::Firestore) {
                Value::Client(client) => self.in_transaction(&client, Default::default(), &second),
                _ => Value::Unknown,
            },
            _ => Value::Unknown,
        }
    }

    pub fn document_method(
        &mut self,
        client: Rc<Client>,
        path: Rc<Vec<Value>>,
        name: &str,
        values: Vec<Value>,
    ) -> Value {
        let document = Value::Document(client.clone(), path.clone());
        match name {
            "doc" | "collection" => {
                let mut path = path.to_vec();
                path.extend(values);
                Value::Document(client, Rc::new(path))
            }
            "get" => self.firestore_read(&client, &document),
            "update" | "set" => {
                let data = values.first().cloned().unwrap_or_default();
                self.firestore_write(&client, &document, &data);
                Value::Unknown
            }
            _ => Value::Unknown,
        }
    }
}
