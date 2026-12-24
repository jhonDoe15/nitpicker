use super::super::sql::{Kind, Token};
use super::tokens::{named, outside_parentheses, parts, skip};
use super::{CONSTRAINTS, Failure, Schema};

const FILLING_TYPES: [&str; 6] = [
    "serial",
    "bigserial",
    "smallserial",
    "serial2",
    "serial4",
    "serial8",
];

impl Schema {
    fn add_column(&mut self, table: &str, action: &[Token], failures: &mut Vec<Failure>) {
        let mut at = 1;
        if action.get(at).is_some_and(|token| {
            token.kind == Kind::Word && CONSTRAINTS.contains(&token.text.as_str())
        }) {
            return;
        }
        skip(action, &mut at, &["column"]);
        let conditional = action.get(at).is_some_and(|token| token.is("if"));
        skip(action, &mut at, &["if", "not", "exists"]);
        let Some(column) = named(action, &mut at) else {
            return;
        };
        let definition = outside_parentheses(&action[at..]);
        let has = |word: &str| definition.iter().any(|token| token.is(word));
        let defaulted = definition.iter().enumerate().any(|(found, token)| {
            token.is("default") && (found == 0 || !definition[found - 1].is("set"))
        });
        let mut kind_at = at;
        let filled = defaulted
            || has("generated")
            || named(action, &mut kind_at).is_some_and(|kind| {
                FILLING_TYPES.contains(&kind.as_str()) || self.domains.contains(&kind)
            });
        let required = definition
            .windows(2)
            .any(|pair| pair[0].is("not") && pair[1].is("null"))
            || has("primary");
        let Some(known) = self.tables.get_mut(table) else {
            return;
        };
        if (!known.columns.insert(column.clone()) || known.partial) && conditional {
            return;
        }
        if known.new || known.emptied || filled {
            return;
        }
        let line = action.first().map_or(1, |token| token.line);
        if required {
            failures.push(Failure {
                line,
                message: format!(
                    "Adding the NOT NULL column {column} to {table} without a default fails as soon as \
                     the table has a row. Give it a DEFAULT, or add it nullable, fill it and then set \
                     NOT NULL."
                ),
            });
        } else {
            self.unfilled.insert((table.to_string(), column), line);
        }
    }

    fn set_not_null(&mut self, table: &str, action: &[Token], failures: &mut Vec<Failure>) {
        let mut at = 1;
        skip(action, &mut at, &["column"]);
        let Some(column) = named(action, &mut at) else {
            return;
        };
        let rest: Vec<&str> = action[at..]
            .iter()
            .map(|token| token.text.as_str())
            .collect();
        if rest.starts_with(&["set", "default"]) {
            return;
        }
        if rest != ["set", "not", "null"] {
            self.unfilled.remove(&(table.to_string(), column));
            return;
        }
        let waiting = self
            .unfilled
            .remove(&(table.to_string(), column.clone()))
            .is_some();
        if waiting && self.tables.get(table).is_some_and(|known| !known.emptied) {
            failures.push(Failure {
                line: action.first().map_or(1, |token| token.line),
                message: format!(
                    "Setting {column} of {table} NOT NULL fails on existing rows: this change adds the \
                     column without a value and nothing fills it first."
                ),
            });
        }
    }

    fn rename_column(&mut self, table: &str, action: &[Token]) {
        let mut at = 1;
        skip(action, &mut at, &["column"]);
        let old = named(action, &mut at);
        skip(action, &mut at, &["to"]);
        if let (Some(old), Some(new), Some(known)) =
            (old, named(action, &mut at), self.tables.get_mut(table))
        {
            known.columns.remove(&old);
            known.columns.insert(new);
        }
    }

    pub(super) fn alter(&mut self, tokens: &[Token], failures: &mut Vec<Failure>) {
        let mut at = 2;
        skip(tokens, &mut at, &["if", "exists", "only"]);
        let Some(table) = named(tokens, &mut at) else {
            return;
        };
        for action in parts(&tokens[at..]) {
            let Some(first) = action.first() else {
                continue;
            };
            if first.is("add") {
                self.add_column(&table, action, failures);
            } else if first.is("alter") {
                self.set_not_null(&table, action, failures);
            } else if first.is("rename") && !action.get(1).is_some_and(|token| token.is("to")) {
                self.rename_column(&table, action);
            } else if first.is("rename") {
                let mut to = 2;
                if let (Some(new), Some(known)) =
                    (named(action, &mut to), self.tables.remove(&table))
                {
                    self.tables.insert(new, known);
                }
            }
        }
    }
}
