use super::databases::Database;
use super::settings::Level;

#[derive(Debug, Clone, PartialEq)]
pub enum Reason {
    None,
    DefaultLevel(Database),
    Level(Level, Database),
    LateLock,
    LockWithoutTransaction,
    OwnCall(Level),
    Joined(Level, String),
    QueryIgnoresVersion,
    ColumnIgnoresVersion,
    ReadAgainOnSave,
    LimitOnly,
}

impl Reason {
    pub fn text(&self) -> &'static str {
        match self {
            Reason::None => "none",
            Reason::DefaultLevel(_) => "defaultLevel",
            Reason::Level(..) => "level",
            Reason::LateLock => "lateLock",
            Reason::LockWithoutTransaction => "lockWithoutTransaction",
            Reason::OwnCall(_) => "ownCall",
            Reason::Joined(..) => "joined",
            Reason::QueryIgnoresVersion => "queryIgnoresVersion",
            Reason::ColumnIgnoresVersion => "columnIgnoresVersion",
            Reason::ReadAgainOnSave => "readAgainOnSave",
            Reason::LimitOnly => "limitOnly",
        }
    }

    pub fn facts(&self) -> Vec<(&'static str, serde_json::Value)> {
        let mut facts = vec![("reason", self.text().into())];
        match self {
            Reason::DefaultLevel(database) => facts.push(("database", database.text().into())),
            Reason::Level(level, database) => {
                facts.extend([("level", level.text().into()), ("database", database.text().into())]);
            }
            Reason::OwnCall(level) => facts.push(("level", level.text().into())),
            Reason::Joined(level, outer) => {
                facts.extend([("level", level.text().into()), ("outer", outer.clone().into())]);
            }
            _ => {}
        }
        facts
    }
}
