mod alter;
mod tokens;

use super::sql::{self, Kind, Statement, Token};
use std::collections::{HashMap, HashSet};
use tokens::{named, parts, skip};

pub const RULE: &str = "migration-not-null";

#[derive(Default)]
struct Table {
    columns: HashSet<String>,
    new: bool,
    emptied: bool,
    partial: bool,
}

#[derive(Default)]
pub struct Schema {
    tables: HashMap<String, Table>,
    domains: HashSet<String>,
    unfilled: HashMap<(String, String), usize>,
}

pub struct Failure {
    pub line: usize,
    pub message: String,
}

const CONSTRAINTS: [&str; 7] = [
    "constraint",
    "primary",
    "unique",
    "foreign",
    "check",
    "exclude",
    "like",
];
impl Schema {
    fn create(&mut self, tokens: &[Token], new: bool) {
        let mut at = 1;
        skip(
            tokens,
            &mut at,
            &[
                "or",
                "replace",
                "global",
                "local",
                "temp",
                "temporary",
                "unlogged",
            ],
        );
        if tokens.get(at).is_some_and(|token| token.is("domain")) {
            at += 1;
            if let Some(name) = named(tokens, &mut at)
                && tokens.iter().any(|token| token.is("default"))
            {
                self.domains.insert(name);
            }
            return;
        }
        if !tokens.get(at).is_some_and(|token| token.is("table")) {
            return;
        }
        at += 1;
        let conditional = tokens.get(at).is_some_and(|token| token.is("if"));
        skip(tokens, &mut at, &["if", "not", "exists"]);
        let Some(name) = named(tokens, &mut at) else {
            return;
        };
        if conditional && self.tables.contains_key(&name) {
            return;
        }
        let mut table = Table {
            new,
            ..Table::default()
        };
        table.partial = tokens
            .iter()
            .any(|token| token.is("like") || token.is("inherits"));
        if tokens.get(at).is_some_and(|token| token.is("(")) {
            let end = tokens.len().saturating_sub(1);
            let body = tokens.get(at + 1..end).unwrap_or_default();
            for part in parts(body) {
                if let Some(first) = part
                    .first()
                    .filter(|first| !CONSTRAINTS.iter().any(|word| first.is(word)))
                {
                    table.columns.insert(first.text.clone());
                }
            }
        }
        self.tables.insert(name, table);
    }

    fn forget_mentioned(&mut self, statement: &Statement) {
        let opaque = statement.first().is_some_and(|first| {
            ["do", "call", "select", "with"]
                .iter()
                .any(|word| first.is(word))
        });
        self.unfilled.retain(|(_, column), _| {
            !opaque
                && !statement.iter().any(|token| {
                    token.text == *column
                        || (token.kind == Kind::Text && token.text.to_lowercase().contains(column))
                })
        });
    }

    fn empty(&mut self, tokens: &[Token], mut at: usize) {
        skip(tokens, &mut at, &["table", "only", "from"]);
        while let Some(name) = named(tokens, &mut at) {
            if let Some(table) = self.tables.get_mut(&name) {
                table.emptied = true;
            }
            skip(tokens, &mut at, &[","]);
        }
    }

    fn drop_tables(&mut self, tokens: &[Token]) {
        let mut at = 1;
        if !tokens.get(at).is_some_and(|token| token.is("table")) {
            return;
        }
        at += 1;
        skip(tokens, &mut at, &["if", "exists"]);
        while let Some(name) = named(tokens, &mut at) {
            self.tables.remove(&name);
            skip(tokens, &mut at, &[","]);
        }
    }

    pub fn forget(&mut self) {
        self.unfilled.clear();
    }

    pub fn apply(&mut self, source: &str, new: bool) -> Vec<Failure> {
        let mut failures = Vec::new();
        for statement in sql::statements(sql::up_section(source)) {
            let Some(first) = statement.first() else {
                continue;
            };
            let altering =
                first.is("alter") && statement.get(1).is_some_and(|token| token.is("table"));
            if !altering {
                self.forget_mentioned(&statement);
            }
            if first.is("create") {
                self.create(&statement, new);
            } else if altering {
                self.alter(&statement, &mut failures);
            } else if first.is("drop") {
                self.drop_tables(&statement);
            } else if first.is("truncate")
                || (first.is("delete") && !statement.iter().any(|token| token.is("where")))
            {
                self.empty(&statement, 1);
            }
        }
        if !new {
            self.unfilled.clear();
            for table in self.tables.values_mut() {
                table.emptied = false;
            }
            return Vec::new();
        }
        failures
    }
}
