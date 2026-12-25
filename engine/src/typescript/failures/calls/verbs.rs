//! What the first word of a name says that a call does.
use crate::typescript::support::words::words;

/// What a call does to stored things.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Read,
    Remove,
    Make,
    /// Stores the whole value it is given.
    Store,
    /// Leaves out what it is not given.
    Patch,
    /// Any other change of an item.
    Change,
    /// Marks an item as done.
    Finish,
}

const READING: &[&str] = &[
    "get", "find", "list", "fetch", "load", "read", "query", "select", "search", "count", "look", "lookup", "has",
    "is", "was", "exists", "check", "retrieve", "scan", "all", "first", "one",
];
const REMOVING: &[&str] = &[
    "delete",
    "remove",
    "revoke",
    "cancel",
    "disable",
    "deactivate",
    "stop",
    "terminate",
    "destroy",
    "detach",
    "kill",
    "unlink",
    "invalidate",
    "expire",
    "block",
    "purge",
];
const MAKING: &[&str] = &["create", "insert", "register", "add", "send", "charge", "post"];
const STORING: &[&str] = &["set", "put", "save", "store", "write", "upsert", "replace", "persist"];
const PATCHING: &[&str] = &["update", "patch"];
const CHANGING: &[&str] = &["notify", "publish", "enqueue", "accept"];
const FINISHING: &[&str] = &["mark", "complete", "finish", "close"];

impl Act {
    pub fn of_name(name: &str) -> Option<Act> {
        let words = words(name);
        let first = words.first()?.as_str();
        let known = |verbs: &[&str]| verbs.contains(&first);
        match () {
            () if known(READING) => {
                let may_write = words.windows(2).any(|pair| pair[0] == "or" && MAKING.contains(&pair[1].as_str()));
                (!may_write).then_some(Act::Read)
            }
            () if known(REMOVING) => Some(Act::Remove),
            () if known(MAKING) => Some(Act::Make),
            () if known(STORING) => Some(Act::Store),
            () if known(PATCHING) => Some(Act::Patch),
            () if known(FINISHING) => Some(Act::Finish),
            () if known(CHANGING) => Some(Act::Change),
            () => None,
        }
    }

    /// What an HTTP method does.
    pub fn of_method(method: &str) -> Option<Act> {
        match method.to_ascii_uppercase().as_str() {
            "GET" | "HEAD" => Some(Act::Read),
            "POST" => Some(Act::Make),
            "PUT" => Some(Act::Store),
            "PATCH" => Some(Act::Patch),
            "DELETE" => Some(Act::Remove),
            _ => None,
        }
    }

    /// What a statement in SQL does.
    pub fn of_sql(text: &str) -> Option<Act> {
        match text.split_whitespace().next()?.to_ascii_uppercase().as_str() {
            "SELECT" => Some(Act::Read),
            "INSERT" => Some(Act::Make),
            "UPDATE" | "ALTER" => Some(Act::Patch),
            "REPLACE" => Some(Act::Store),
            "DELETE" | "TRUNCATE" | "DROP" => Some(Act::Remove),
            _ => None,
        }
    }

    pub fn is_change(self) -> bool {
        self != Act::Read
    }
}
