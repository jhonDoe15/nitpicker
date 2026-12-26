mod pools;

use super::databases::{Database, database, demoted};
use crate::java::effects::classes::index::ClassIndex;
use crate::java::live_jobs::settings::files::Files;
use std::collections::BTreeSet;

const LEVELS: &[&str] = &[
    "transactionisolation",
    "transactionisolationname",
    "transactionisolationlevel",
];
const FIRST_STATEMENTS: &[&str] = &["initsql", "initsqls"];
const DRIVERS: &[(&str, Database)] = &[
    ("org/postgresql/Driver", Database::PostgreSql),
    ("com/mysql/cj/jdbc/Driver", Database::MySql),
    ("com/mysql/jdbc/Driver", Database::MySql),
    ("org/mariadb/jdbc/Driver", Database::Other),
    ("oracle/jdbc/OracleDriver", Database::Other),
    ("com/microsoft/sqlserver/jdbc/SQLServerDriver", Database::Other),
    ("com/ibm/db2/jcc/DB2Driver", Database::Other),
    ("org/sqlite/JDBC", Database::Other),
    ("io/cockroachdb/jdbc/CockroachDriver", Database::Other),
];
const MARIADB: &str = "org/mariadb/jdbc/Driver";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Default,
    ReadUncommitted,
    ReadCommitted,
    RepeatableRead,
    Serializable,
    Unknown,
}

impl Level {
    pub fn named(name: &str) -> Level {
        match name {
            "DEFAULT" => Level::Default,
            "READ_UNCOMMITTED" => Level::ReadUncommitted,
            "READ_COMMITTED" => Level::ReadCommitted,
            "REPEATABLE_READ" => Level::RepeatableRead,
            "SERIALIZABLE" => Level::Serializable,
            _ => Level::Unknown,
        }
    }

    pub fn numbered(number: i64) -> Level {
        match number {
            -1 => Level::Default,
            1 => Level::ReadUncommitted,
            2 => Level::ReadCommitted,
            4 => Level::RepeatableRead,
            8 => Level::Serializable,
            _ => Level::Unknown,
        }
    }

    fn written(text: &str) -> Level {
        if let Ok(number) = text.trim().parse() {
            return Level::numbered(number);
        }
        let plain: String = text
            .chars()
            .filter(char::is_ascii_alphabetic)
            .collect::<String>()
            .to_ascii_lowercase();
        let known = [
            ("serializable", Level::Serializable),
            ("repeatableread", Level::RepeatableRead),
            ("readcommitted", Level::ReadCommitted),
            ("readuncommitted", Level::ReadUncommitted),
        ];
        let found: Vec<Level> = known
            .iter()
            .filter(|(name, _)| plain.contains(name))
            .map(|(_, level)| *level)
            .collect();
        if let [level] = found[..] { level } else { Level::Unknown }
    }

    pub fn text(self) -> &'static str {
        match self {
            Level::Default => "DEFAULT",
            Level::ReadUncommitted => "READ_UNCOMMITTED",
            Level::ReadCommitted => "READ_COMMITTED",
            Level::RepeatableRead => "REPEATABLE_READ",
            Level::Serializable => "SERIALIZABLE",
            Level::Unknown => "UNKNOWN",
        }
    }

    pub fn is_strict(self) -> bool {
        matches!(self, Level::RepeatableRead | Level::Serializable)
    }
}

#[derive(Debug, Default)]
pub struct Settings {
    pub databases: BTreeSet<Database>,
    levels: BTreeSet<Level>,
    pub advised: bool,
}

fn settings_file(name: &str) -> bool {
    let known = name.starts_with("application") || name.starts_with("bootstrap");
    known && [".properties", ".yml", ".yaml"].iter().any(|end| name.ends_with(end))
}

impl Settings {
    pub fn read(index: &ClassIndex, roots: &[String], built_in_code: bool) -> Settings {
        let mut files = Files::default();
        let mut settings = Settings::default();
        for root in roots {
            let walked = walkdir::WalkDir::new(root)
                .sort_by_file_name()
                .into_iter()
                .filter_map(Result::ok);
            for file in walked {
                let name = file.file_name().to_string_lossy();
                if settings_file(&name) && file.depth() <= 2 {
                    let text = std::fs::read_to_string(file.path()).unwrap_or_default();
                    files.read(&text, name.ends_with(".properties"));
                } else if name.ends_with(".xml") {
                    let text = std::fs::read_to_string(file.path()).unwrap_or_default();
                    settings.advised |= pools::advised(&text);
                    settings.levels.extend(pools::levels(&text));
                }
            }
        }
        let pairs = files
            .values
            .iter()
            .flat_map(|(key, values)| values.iter().map(move |value| (&**key, &**value)));
        settings.take(&pairs.collect::<Vec<_>>());
        if settings.databases.is_empty() {
            let known = DRIVERS.iter().filter(|(driver, _)| index.library(driver).is_some());
            settings.databases.extend(known.map(|(_, database)| *database));
        }
        if settings.databases.contains(&Database::MySql) && index.library(MARIADB).is_some() {
            settings.databases.insert(Database::Other);
        }
        if built_in_code || files.unclear {
            settings.levels.insert(Level::Unknown);
        }
        settings
    }

    fn take(&mut self, pairs: &[(&str, &str)]) {
        for (key, value) in pairs {
            if let Some(found) = database(value) {
                self.databases.insert(found);
            }
            let first = FIRST_STATEMENTS.iter().any(|end| key.ends_with(end));
            let sets_a_level = value.to_ascii_lowercase().contains("isolation");
            let of_a_connection = value.contains("jdbc:") || first;
            if LEVELS.iter().any(|end| key.ends_with(end)) || of_a_connection && sets_a_level {
                self.levels.insert(Level::written(value));
            } else if first && value.contains("${") {
                self.levels.insert(Level::Unknown);
            }
        }
        let values: Vec<String> = pairs.iter().map(|(_, value)| value.to_ascii_lowercase()).collect();
        if self.databases.iter().any(|database| demoted(*database, &values)) {
            self.databases.insert(Database::Other);
        }
    }

    pub fn losing(&self, level: Level) -> Option<(Database, Option<Level>)> {
        let first = *self.databases.iter().next()?;
        let loses = |level: Level| self.databases.iter().all(|database| database.loses(level));
        if level != Level::Default {
            return loses(level).then_some((first, Some(level)));
        }
        let set: Vec<Level> = self
            .levels
            .iter()
            .copied()
            .filter(|level| *level != Level::Default)
            .collect();
        if !set.iter().all(|level| loses(*level)) || !loses(Level::Default) {
            return None;
        }
        Some((first, set.first().copied()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(pairs: &[(&str, &str)]) -> Settings {
        let mut settings = Settings::default();
        settings.take(pairs);
        settings
    }

    #[test]
    fn a_first_statement_without_a_level_changes_nothing() {
        let url = ("springdatasourceurl", "jdbc:mysql://db/shop");
        let settings = of(&[url, ("springdatasourcehikariconnectioninitsql", "SET NAMES utf8mb4")]);
        assert_eq!(settings.losing(Level::Default), Some((Database::MySql, None)));
    }

    #[test]
    fn a_profile_with_a_strict_level_makes_the_default_silent() {
        let url = ("springdatasourceurl", "jdbc:postgresql://db/shop");
        let level = |value| ("springdatasourcehikaritransactionisolation", value);
        let settings = of(&[
            url,
            level("TRANSACTION_READ_COMMITTED"),
            level("TRANSACTION_SERIALIZABLE"),
        ]);
        assert_eq!(settings.losing(Level::Default), None);
        assert_eq!(
            settings.losing(Level::ReadCommitted),
            Some((Database::PostgreSql, Some(Level::ReadCommitted)))
        );
    }
}
