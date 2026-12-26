//! `kinds/KindTable.java`: which owner types and method names are database, remote or message I/O. The rows are
//! data (`kinds.json`, first written from the Java table, which left with the Java pass in #3160; edit the file
//! itself now) and keep the table's order: the first row that matches wins.
use fancy_regex::Regex;
use rustc_hash::FxHashMap;
use serde::Deserialize;
use std::sync::{Arc, OnceLock, RwLock};

pub const DATABASE: &str = "database";
pub const REMOTE: &str = "remote";
pub const MESSAGE: &str = "message";

#[derive(Deserialize)]
struct Row {
    #[serde(rename = "type")]
    kind_of: String,
    kind: String,
    include: Option<String>,
    exclude: Option<String>,
}

pub struct Entry {
    pub owner: String,
    pub kind: &'static str,
    include: Option<Regex>,
    exclude: Option<Regex>,
}

/// A Java pattern used with `matches()`: the whole name, with `\w` as ASCII word characters.
pub fn whole(pattern: &str) -> Regex {
    let ascii = pattern.replace("\\w", "[A-Za-z0-9_]");
    Regex::new(&format!("\\A(?:{ascii})\\z")).expect("the patterns of kinds.json are valid")
}

fn hit(pattern: Option<&Regex>, name: &str) -> Option<bool> {
    pattern.map(|pattern| pattern.is_match(name).unwrap_or(false))
}

impl Entry {
    /// `Entry.allows`: the name is not excluded.
    pub fn allows(&self, name: &str) -> bool {
        hit(self.exclude.as_ref(), name) != Some(true)
    }

    /// `Entry.matches`: the name is included, when the row includes names, and not excluded.
    pub fn matches(&self, name: &str) -> bool {
        hit(self.include.as_ref(), name) != Some(false) && self.allows(name)
    }
}

pub fn entries() -> &'static [Entry] {
    static ENTRIES: OnceLock<Vec<Entry>> = OnceLock::new();
    ENTRIES.get_or_init(|| {
        let rows: Vec<Row> = serde_json::from_str(include_str!("kinds.json")).expect("kinds.json is valid");
        let entry = |row: Row| {
            let kind = [DATABASE, REMOTE, MESSAGE]
                .into_iter()
                .find(|kind| *kind == row.kind)
                .expect("a known kind");
            Entry {
                owner: row.kind_of,
                kind,
                include: row.include.as_deref().map(whole),
                exclude: row.exclude.as_deref().map(whole),
            }
        };
        rows.into_iter().map(entry).collect()
    })
}

type Rows = Arc<[&'static Entry]>;

/// The rows that take a method of the name, in the order of the table. The table is the same for every module of a run,
/// so a name is matched against its patterns once.
pub fn rows_for(name: &str) -> Rows {
    static KNOWN: OnceLock<RwLock<FxHashMap<String, Rows>>> = OnceLock::new();
    let known = KNOWN.get_or_init(RwLock::default);
    let read = known.read().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(rows) = read.get(name) {
        return rows.clone();
    }
    drop(read);
    let rows: Rows = entries().iter().filter(|entry| entry.matches(name)).collect();
    let mut kept = known.write().unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.insert(name.to_string(), rows.clone());
    rows
}

/// What the table says about a call of `method`: `below` tells whether the receiver is of a row's type or a subtype.
/// A kind when the call is I/O, `"none"` when rows cover the type but none takes the method, and `""` when no row
/// covers the type, so nothing is known.
pub fn call_kind(method: &str, below: impl Fn(&str) -> bool) -> &'static str {
    let mut answer = "";
    for entry in entries().iter().filter(|entry| below(&entry.owner)) {
        if entry.matches(method) {
            return entry.kind;
        }
        answer = "none";
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(owner: &str) -> &'static Entry {
        entries().iter().find(|entry| entry.owner == owner).expect("row")
    }

    #[test]
    fn the_table_has_the_rows_of_the_java_pass_in_order() {
        assert_eq!(entries().len(), 91);
        assert_eq!(entries()[0].owner, "org/springframework/data/repository/Repository");
        assert_eq!(entries()[90].owner, "software/amazon/awssdk/core/SdkClient");
    }

    #[test]
    fn the_rows_for_a_name_are_the_ones_that_match_it_in_order() {
        for name in ["save", "find", "executeQuery", "close", "toBuilder", "save"] {
            let owners: Vec<&str> = rows_for(name).iter().map(|entry| entry.owner.as_str()).collect();
            let matching = entries().iter().filter(|entry| entry.matches(name));
            assert_eq!(
                owners,
                matching.map(|entry| entry.owner.as_str()).collect::<Vec<_>>(),
                "{name}"
            );
        }
    }

    #[test]
    fn names_match_whole_like_java() {
        let repository = row("org/springframework/data/repository/Repository");
        assert!(repository.matches("save") && repository.matches("getByName") && repository.matches("getAllActive"));
        assert!(!repository.matches("getName") && !repository.matches("isNew") && !repository.matches("close"));
        assert!(repository.matches("gets") && repository.matches("getÉtat"));
        let manager = row("jakarta/persistence/EntityManager");
        assert!(manager.matches("find") && !manager.matches("findAll") && manager.allows("close"));
        let statement = row("java/sql/Statement");
        assert!(statement.matches("executeQuery") && !statement.matches("executeé"));
    }
}
