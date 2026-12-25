//! The one-line description of each built-in rule, one table per kind of rule. A line holds the rule's name, where
//! its text comes from (a rule of nitpicker's reference such as `errorprone/ArrayEquals`, or `own` for a text kept in
//! `core/reference/engine/own-descriptions.json`) and the text, tabs between them.
//! `node core/reference/engine/write-engine-descriptions.mts` refreshes the texts from nitpicker's reference; a rule
//! with no line fails the `list-rules` tests, and so does a line that names no rule.
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Table {
    Java,
    ErrorProne,
    SpotBugs,
    TypeScript,
}

pub const TABLES: [Table; 4] = [Table::Java, Table::ErrorProne, Table::SpotBugs, Table::TypeScript];

impl Table {
    fn text(self) -> &'static str {
        match self {
            Table::Java => include_str!("descriptions/java.tsv"),
            Table::ErrorProne => include_str!("descriptions/errorprone.tsv"),
            Table::SpotBugs => include_str!("descriptions/spotbugs.tsv"),
            Table::TypeScript => include_str!("descriptions/typescript.tsv"),
        }
    }

    /// The rule names and descriptions of the table, in its order.
    pub fn lines(self) -> impl Iterator<Item = (&'static str, &'static str)> {
        self.text().lines().filter(|line| !line.is_empty()).filter_map(|line| {
            let mut columns = line.splitn(3, '\t');
            let name = columns.next()?;
            columns.next()?;
            Some((name, columns.next()?))
        })
    }

    /// The description of the rule `name`.
    pub fn of(self, name: &str) -> Option<&'static str> {
        static INDEX: [OnceLock<HashMap<&str, &str>>; 4] =
            [OnceLock::new(), OnceLock::new(), OnceLock::new(), OnceLock::new()];
        let at = TABLES.iter().position(|table| *table == self).expect("listed");
        INDEX[at].get_or_init(|| self.lines().collect()).get(name).copied()
    }
}
