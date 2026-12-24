pub mod entities;
pub mod managers;
pub mod mappers;
pub mod repositories;
pub mod statements;

use super::judge::Reason;
use super::values::{Value, names};
use super::walk::{Site, Walk};
use crate::java::bytecode::class::Method;
use crate::java::effects::stale::bulk::position;
use statements::{Condition, Statement, Test, Written};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Library {
    Jpa,
    Jdbc,
    MyBatis,
    Mongo,
}

impl Library {
    pub fn text(self) -> &'static str {
        match self {
            Library::Jpa => "jpa",
            Library::Jdbc => "jdbc",
            Library::MyBatis => "mybatis",
            Library::Mongo => "mongodb",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lock {
    None,
    Rows,
    Jpa,
    Unclear,
}

pub type Keys = Vec<(String, Value)>;

#[derive(Debug, Clone)]
pub struct Read {
    pub library: Library,
    pub entity: Option<String>,
    pub table: String,
    pub column: Option<String>,
    pub keys: Keys,
    pub transaction: Option<usize>,
    pub ignored: Option<Reason>,
    pub hidden: bool,
    pub locked: bool,
    pub lock_without_transaction: bool,
    pub managed: bool,
    pub late: bool,
}

pub struct Hold {
    pub transaction: Option<usize>,
    pub row: Option<usize>,
    pub keys: Keys,
    pub locks: bool,
    pub after: usize,
}

pub struct Change {
    pub object: Value,
    pub owner: Arc<str>,
    pub field: Arc<str>,
    pub value: Value,
    pub at: Site,
    pub guarded: bool,
    pub judged: bool,
}

pub struct Query {
    pub library: Library,
    pub entity: Option<String>,
    pub table: String,
    pub column: String,
    pub shown: String,
    pub value: Value,
    pub keys: Keys,
    pub limited: bool,
    pub at: Site,
}

pub struct Source<'t> {
    pub library: Library,
    pub entity: Option<&'t str>,
    pub table: &'t str,
    pub parts: bool,
    pub lock: Lock,
    pub native: bool,
}

pub type Bind<'b> = &'b dyn Fn(&str) -> Value;

pub fn bound(method: &Method, arguments: &[Value], name: &str) -> Value {
    let own = |at: usize| arguments.get(at).cloned().unwrap_or(Value::Unknown);
    match position(method, name) {
        Some(at) => own(at),
        None if name.starts_with(':') => Value::any(arguments.iter().cloned()),
        None => Value::Unknown,
    }
}

fn literal(text: &str) -> Value {
    text.parse().map_or_else(|_| Value::Text(Arc::from(text)), Value::Int)
}

pub fn given(written: &Written, bind: Bind) -> Value {
    match written {
        Written::Parameter(name) => bind(name),
        Written::Literal(text) => literal(text),
        Written::Other => Value::Unknown,
    }
}

pub fn keys(conditions: &[Condition], bind: Bind) -> Keys {
    let equal = conditions.iter().filter(|condition| condition.test == Test::Equal);
    equal.filter_map(|condition| Some((condition.column.clone()?, given(&condition.value, bind)))).collect()
}

impl Walk<'_> {
    pub fn read(&mut self, library: Library, entity: Option<&str>, table: &str, keys: Keys) -> Read {
        let context = self.context.clone();
        let mut read = Read {
            library,
            entity: entity.map(String::from),
            table: table.to_string(),
            column: None,
            keys,
            transaction: context.transaction,
            ignored: context.ignored,
            hidden: self.guarded(),
            locked: false,
            lock_without_transaction: false,
            managed: library == Library::Jpa,
            late: false,
        };
        read.locked = self.holds.iter().any(|hold| self.covers(hold, &read));
        read
    }

    pub fn add_read(&mut self, mut read: Read, lock: Lock) -> Value {
        match lock {
            Lock::None => {}
            Lock::Unclear => read.hidden = true,
            Lock::Jpa if read.transaction.is_none() => read.hidden = true,
            Lock::Rows if read.transaction.is_none() => read.lock_without_transaction = true,
            Lock::Rows | Lock::Jpa => {
                read.late = !read.locked && read.column.is_none() && self.loaded_before(&read);
                read.locked = !read.late;
                let (transaction, keys) = (read.transaction, read.keys.clone());
                let number = self.reads.len();
                self.holds.push(Hold { transaction, row: Some(number), keys, locks: true, after: number });
            }
        }
        let column = read.column.is_some();
        self.reads.push(read);
        let number = self.reads.len() - 1;
        if column { Value::Number(number) } else { Value::Row(number) }
    }

    fn loaded_before(&self, read: &Read) -> bool {
        self.reads.iter().enumerate().any(|(number, earlier)| {
            let same = earlier.managed && earlier.column.is_none() && earlier.transaction == read.transaction;
            same && !earlier.locked && self.same_row(number, read.entity.as_deref(), &read.keys)
        })
    }

    fn covers(&self, hold: &Hold, read: &Read) -> bool {
        if hold.transaction != read.transaction && hold.transaction.is_some() {
            return false;
        }
        let shown = hold.keys.iter().any(|(_, value)| value.ways().iter().all(Value::is_key));
        let same = |(_, held): &(String, Value)| read.keys.iter().any(|(_, key)| key.meets(held));
        let through = |(_, key): &(String, Value)| hold.row.is_some_and(|row| key.comes_from(row));
        !shown || hold.keys.iter().any(same) || read.keys.iter().any(through)
    }

    pub fn same_row(&self, number: usize, entity: Option<&str>, keys: &Keys) -> bool {
        let read = &self.reads[number];
        let id = read.entity.as_deref().and_then(|entity| self.world.tables.id(entity));
        let of_the_object = |(column, value): &(String, Value)| {
            let name = id.as_deref().filter(|id| self.is_id(read.entity.as_deref(), id, column));
            name.is_some_and(|id| value.meets(&Value::Row(number).field(id)))
        };
        if keys.iter().any(of_the_object) {
            return true;
        }
        let named = |column: &str| self.key_name(entity, column);
        let of_read = |column: &str| self.key_name(read.entity.as_deref(), column);
        let partner = |(column, value): &(String, Value)| {
            keys.iter().find(|(other, _)| named(other) == of_read(column)).map(|(_, other)| other.meets(value))
        };
        let answers: Vec<Option<bool>> = read.keys.iter().map(partner).collect();
        !answers.is_empty() && answers.iter().all(|answer| *answer == Some(true))
    }

    fn is_id(&self, entity: Option<&str>, id: &str, column: &str) -> bool {
        let stored = entity.map(|entity| self.world.tables.column(entity, id));
        column == names::plain(id) || stored.as_deref() == Some(column)
    }

    fn key_name(&self, entity: Option<&str>, column: &str) -> String {
        let id = entity.and_then(|entity| self.world.tables.id(entity));
        match id {
            Some(id) if self.is_id(entity, &id, column) => "id".to_string(),
            _ => column.to_string(),
        }
    }

    pub fn update(&mut self, text: &str, source: &Source, bind: Bind, at: Site) {
        let hidden = statements::locks_otherwise(text);
        let Some(statement) = Statement::update(text).filter(|statement| !statement.unclear && !hidden) else {
            self.locked = true;
            return;
        };
        let keys = keys(&statement.conditions, bind);
        let table = if source.table.is_empty() { statement.table.as_str() } else { source.table };
        for set in &statement.sets {
            self.written.insert(names::slot(table, &set.column));
            let entity = source.entity.filter(|entity| self.world.tables.is_table(entity, &statement.table));
            let Some(limited) = statement.limit(&set.column) else { continue };
            let query = Query {
                library: source.library,
                entity: entity.map(String::from),
                table: table.to_string(),
                column: self.stored_column(source, entity, &set.column),
                shown: set.name.clone(),
                value: given(&set.value, bind),
                keys: keys.clone(),
                limited,
                at,
            };
            self.judge_query(query);
        }
        self.hold_the_row(&statement, keys);
    }

    fn stored_column(&self, source: &Source, entity: Option<&str>, name: &str) -> String {
        let entity = entity.filter(|_| !source.native);
        entity.map_or_else(|| name.to_string(), |entity| self.world.tables.column(entity, name))
    }

    fn hold_the_row(&mut self, statement: &Statement, keys: Keys) {
        let claims =
            statement.sets.iter().any(|set| statement.conditions.iter().any(|condition| condition.names(&set.column)));
        let transaction = self.context.transaction.filter(|_| !claims);
        if claims || transaction.is_some() {
            self.hold(transaction, keys);
        }
    }

    pub fn hold(&mut self, transaction: Option<usize>, keys: Keys) {
        self.holds.push(Hold { transaction, row: None, keys, locks: false, after: self.reads.len() });
    }

    pub fn select(&mut self, text: &str, source: &Source, bind: Bind) -> Value {
        if statements::locks_otherwise(text) {
            self.locked = true;
            return self.make(None);
        }
        let lock = if statements::locks_rows(text) { Lock::Rows } else { source.lock };
        let Some(statement) = Statement::select(text).filter(|statement| !statement.unclear) else {
            self.locked |= lock != Lock::None;
            return self.make(None);
        };
        let table = if source.table.is_empty() { statement.table.as_str() } else { source.table };
        let entity = source.entity.filter(|entity| self.world.tables.is_table(entity, &statement.table));
        let mut read = self.read(source.library, entity, table, keys(&statement.conditions, bind));
        let column = statement.column.as_deref().filter(|_| !source.parts);
        read.column = column.map(|column| self.stored_column(source, entity, column));
        if read.column.is_none() && (!source.parts || read.entity.is_none() && source.library != Library::MyBatis) {
            read.managed = false;
            self.add_read(read, lock);
            return self.make(None);
        }
        if source.parts {
            read.entity = source.entity.map(String::from);
        }
        self.add_read(read, lock)
    }
}
