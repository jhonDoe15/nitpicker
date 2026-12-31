//! Rows that were read, the transactions they were read in, and the locks that are held.
use super::{Client, Level, Value};
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Lock {
    #[default]
    None,
    /// A row lock taken with the read, in this transaction, or in none.
    Read(Option<usize>),
}

#[derive(Clone)]
pub struct Change {
    pub value: Value,
    pub file: usize,
    pub at: u32,
}

pub struct Row {
    pub table: Option<Rc<super::Table>>,
    pub client: Rc<Client>,
    pub key: Vec<(String, Value)>,
    pub tx: Option<usize>,
    pub lock: Lock,
    /// The read had the optimistic lock of the library.
    pub optimistic: bool,
    /// Created here, so nobody else knows it.
    pub fresh: bool,
    pub saveable: bool,
    /// The signed-in user or session, loaded before the handler.
    pub session: bool,
    /// Columns that a builder selected under another name.
    pub aliases: Vec<(String, String)>,
    pub parent: Option<(usize, String)>,
    pub changes: BTreeMap<String, Change>,
    pub replaced_list: bool,
    /// Columns the code compared with a limit.
    pub limited: HashSet<String>,
    /// A lock was asked for, which the next read of the row takes.
    pub lock_requested: bool,
    /// What a component was given to show.
    pub from_props: bool,
}

impl Row {
    pub fn new(client: Rc<Client>) -> Row {
        Row {
            tx: client.tx,
            client,
            table: None,
            key: Vec::new(),
            lock: Lock::None,
            optimistic: false,
            fresh: false,
            saveable: true,
            session: false,
            aliases: Vec::new(),
            parent: None,
            changes: BTreeMap::new(),
            replaced_list: false,
            limited: HashSet::new(),
            from_props: false,
            lock_requested: false,
        }
    }
}

pub struct Transaction {
    pub level: Level,
}

/// A row that stays locked until its transaction ends.
pub struct Held {
    pub tx: usize,
    pub table: Option<String>,
    pub key: Vec<(String, Value)>,
    /// How many reads came before the lock.
    pub after: usize,
}
