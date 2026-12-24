use super::super::values::{Value, names};
use super::super::walk::{Site, Walk};
use super::repositories::lock_mode;
use super::{Hold, Library, Lock, Source, entities};
use crate::java::bytecode::pool::Member;

const MANAGERS: &[&str] = &[
    "jakarta/persistence/EntityManager",
    "javax/persistence/EntityManager",
    "org/hibernate/Session",
    "org/hibernate/SharedSessionContract",
];
const JDBC: &[&str] = &["org/springframework/jdbc/core/JdbcOperations", "org/springframework/jdbc/core/JdbcTemplate"];
const NAMED_JDBC: &str = "org/springframework/jdbc/core/namedparam/";
const JDBC_CLIENT: &str = "org/springframework/jdbc/core/simple/";
const DOCUMENTS: &str = "org/springframework/data/mongodb/core/MongoOperations";
const DOCUMENT_TEMPLATE: &str = "org/springframework/data/mongodb/core/MongoTemplate";

fn mode(value: Option<&Value>) -> Lock {
    match value {
        None => Lock::None,
        Some(Value::Constant(name)) => lock_mode(Some(name)),
        Some(_) => Lock::Unclear,
    }
}

impl Walk<'_> {
    pub fn reads_rows(&self, member: &Member) -> bool {
        let program = self.program();
        program.kinds.is_repository(&member.owner) || self.is_mapper(&member.owner)
    }

    pub fn data_call(&mut self, at: Site, member: &Member, arguments: &[Value], fixed: bool) -> Option<Value> {
        let index = &self.program().index;
        let owner = &*member.owner;
        if self.program().kinds.is_repository(owner) {
            return self.repository_call(at, member, arguments);
        }
        if index.is_subtype_of_any(owner, MANAGERS) {
            return self.manager_call(at, member, arguments);
        }
        if index.is_subtype_of_any(owner, JDBC) {
            return self.jdbc_call(at, member, arguments);
        }
        if owner.starts_with(NAMED_JDBC) || owner.starts_with(JDBC_CLIENT) || owner == "java/sql/Connection" {
            self.unseen_sql(arguments);
            return None;
        }
        if index.is_subtype_of_any(owner, &[DOCUMENTS, DOCUMENT_TEMPLATE]) {
            return self.document_call(at, member, arguments);
        }
        self.mapper_call(at, member, arguments, fixed)
    }

    fn unseen_sql(&mut self, arguments: &[Value]) {
        let texts: Vec<&Value> = arguments.iter().skip(1).filter(|value| matches!(value, Value::Text(_))).collect();
        let plain = |value: &&Value| {
            let Value::Text(text) = value else { return false };
            let text = text.trim_start().to_ascii_lowercase();
            text.starts_with("select")
                && !text.contains("lock")
                && !text.contains("for update")
                && !text.contains("share")
        };
        self.locked |= texts.is_empty() && arguments.len() > 1 || !texts.iter().all(plain);
    }

    fn manager_call(&mut self, at: Site, member: &Member, arguments: &[Value]) -> Option<Value> {
        let argument = arguments.get(1);
        match &*member.name {
            "find" | "get" | "load" | "getReference" => {
                let Value::Class(class) = argument? else { return None };
                let library = self.world.tables.library(class)?;
                let lock = mode(arguments.get(3));
                let id = self.world.tables.id(class).unwrap_or_else(|| "id".to_string());
                let keys = vec![(names::plain(&id), arguments.get(2)?.clone())];
                let read = self.read(library, Some(class), class, keys);
                Some(self.add_read(read, lock))
            }
            "merge" | "update" | "saveOrUpdate" | "persist" | "save" => {
                let saved = argument?.clone();
                self.save(&saved, Library::Jpa, at);
                Some(saved)
            }
            "remove" | "delete" => {
                self.delete(argument?, at);
                None
            }
            "lock" => {
                self.lock_row(argument?, mode(arguments.get(2)));
                Some(Value::Unknown)
            }
            "refresh" => {
                let object = argument?.clone();
                let lock = mode(arguments.get(2));
                self.forget_fields(&object);
                if let Value::Row(number) = object {
                    self.read_again(number, lock);
                }
                Some(Value::Unknown)
            }
            "detach" | "evict" => {
                let object = argument?.clone();
                for number in object.ways().iter().filter_map(Value::row) {
                    self.reads[number].managed = false;
                }
                Some(Value::Unknown)
            }
            "clear" => {
                self.reads.iter_mut().for_each(|read| read.managed = false);
                Some(Value::Unknown)
            }
            "createQuery" | "createNativeQuery" | "createNamedQuery" | "createSQLQuery" => {
                self.unseen_sql(arguments);
                None
            }
            _ => None,
        }
    }

    fn lock_row(&mut self, object: &Value, lock: Lock) {
        let Value::Row(number) = object else {
            self.locked = true;
            return;
        };
        let keys = self.reads[*number].keys.clone();
        match lock {
            Lock::Jpa => {
                let (transaction, after) = (self.context.transaction, self.reads.len());
                self.holds.push(Hold { transaction, row: Some(*number), keys, locks: true, after });
            }
            Lock::None => {}
            _ => self.reads[*number].hidden = true,
        }
    }

    fn read_again(&mut self, number: usize, lock: Lock) {
        let now = self.context.transaction;
        let held = |hold: &Hold| hold.locks && hold.transaction == now && hold.row == Some(number);
        let held = self.holds.iter().any(held);
        let read = &mut self.reads[number];
        read.transaction = now;
        read.locked |= held || lock == Lock::Jpa;
        read.hidden |= lock == Lock::Unclear;
        read.managed = now.is_some();
    }

    fn jdbc_call(&mut self, at: Site, member: &Member, arguments: &[Value]) -> Option<Value> {
        let Some(Value::Text(text)) = arguments.get(1) else {
            self.locked |= !member.name.starts_with("get") && !member.name.starts_with("set");
            return None;
        };
        let given = arguments.iter().skip(2).find_map(|value| self.contents(value)).cloned().unwrap_or_default();
        let bind = |name: &str| {
            let place = name.strip_prefix('?').and_then(|place| place.parse::<usize>().ok());
            place.and_then(|place| given.get(place.checked_sub(1)?)).cloned().unwrap_or(Value::Unknown)
        };
        let source =
            Source { library: Library::Jdbc, entity: None, table: "", parts: false, lock: Lock::None, native: true };
        if text.trim_start().to_ascii_lowercase().starts_with("select") {
            let number = arguments.iter().any(|value| match value {
                Value::Class(class) => entities::number(&format!("L{class};")),
                _ => false,
            });
            let value = self.select(text, &source, &bind);
            return Some(if number { value } else { self.make(None) });
        }
        if ["update", "execute"].contains(&&*member.name) {
            self.update(text, &source, &bind, at);
        }
        Some(self.make(None))
    }

    fn document_call(&mut self, at: Site, member: &Member, arguments: &[Value]) -> Option<Value> {
        match (&*member.name, arguments.get(1), arguments.get(2)) {
            ("findById", Some(key), Some(Value::Class(class))) => {
                self.world.tables.library(class).filter(|library| *library == Library::Mongo)?;
                let id = self.world.tables.id(class).unwrap_or_else(|| "id".to_string());
                let read = self.read(Library::Mongo, Some(class), class, vec![(names::plain(&id), key.clone())]);
                Some(self.add_read(read, Lock::None))
            }
            ("save", Some(saved), _) => {
                let saved = saved.clone();
                self.save(&saved, Library::Mongo, at);
                Some(saved)
            }
            _ => None,
        }
    }
}
