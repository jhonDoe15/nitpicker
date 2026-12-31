//! Which database runs: what `schema.prisma`, a compose file and `package.json` say.
use regex::Regex;
use std::collections::HashSet;
use std::path::Path;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Database {
    Postgres,
    MySql,
    /// A driver that serves MariaDB as well.
    MySqlDriver,
    MariaDb,
    Sqlite,
    /// On the device, or synchronous: no two requests share it.
    Local,
    Cockroach,
    Mongo,
    Firestore,
    SqlServer,
    #[default]
    Unknown,
}

#[derive(Default)]
pub struct Settings {
    /// The folder of each Prisma schema and its database.
    pub schemas: Vec<(String, Database)>,
    /// Mongoose was told by a call to compare versions.
    pub compares_versions: bool,
    /// The `Int`, `Float`, `Decimal` and `BigInt` fields of the schema.
    pub numbers: HashSet<String>,
    pub mariadb: bool,
    pub mysql: bool,
    pub cockroach: bool,
    pub desktop: bool,
}

impl Settings {
    /// The database of the schema that shares the most folders with a file; unknown where two say otherwise.
    pub fn prisma_for(&self, relative: &str) -> Database {
        let shared = |folder: &str| {
            folder
                .split('/')
                .zip(relative.split('/'))
                .take_while(|(left, right)| left == right)
                .count()
        };
        let best = self.schemas.iter().map(|(folder, _)| shared(folder)).max();
        let mut found = self.schemas.iter().filter(|(folder, _)| Some(shared(folder)) == best);
        let first = found.next().map_or(Database::Unknown, |(_, database)| *database);
        if found.all(|(_, database)| *database == first) {
            first
        } else {
            Database::Unknown
        }
    }

    /// What a client of `named` really talks to.
    pub fn database(&self, named: Database) -> Database {
        match named {
            Database::Postgres if self.cockroach => Database::Cockroach,
            Database::MySql | Database::MySqlDriver if self.mariadb => Database::MariaDb,
            Database::MySqlDriver if self.mysql => Database::MySql,
            Database::Sqlite if self.desktop => Database::Local,
            other => other,
        }
    }
}

pub fn provider(name: &str) -> Database {
    match name {
        "postgresql" | "postgres" | "pg" | "pg-native" | "aurora-postgres" => Database::Postgres,
        "mysql" | "aurora-mysql" => Database::MySql,
        "mysql2" => Database::MySqlDriver,
        "mariadb" => Database::MariaDb,
        "sqlite" | "sqlite3" => Database::Sqlite,
        "better-sqlite3" | "sqljs" | "expo" | "capacitor" | "react-native" | "cordova" => Database::Local,
        "cockroachdb" => Database::Cockroach,
        "mongodb" => Database::Mongo,
        "mssql" | "sqlserver" => Database::SqlServer,
        _ => Database::Unknown,
    }
}

static DATASOURCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"datasource\s+\w+\s*\{[^}]*?provider\s*=\s*"(\w+)""#).expect("valid"));
static NUMBER_FIELD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^\s*(\w+)\s+(?:Int|Float|Decimal|BigInt)\b").expect("valid"));
static IMAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"image:\s*["']?([\w./-]+)"#).expect("valid"));

fn read_file(settings: &mut Settings, root: &Path, file: &Path) {
    let name = file.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    let is_compose = (name.starts_with("docker-compose") || name.starts_with("compose"))
        && (name.ends_with(".yml") || name.ends_with(".yaml"));
    if !(is_compose || name.ends_with(".prisma") || name == "package.json") {
        return;
    }
    let Ok(text) = std::fs::read_to_string(file) else {
        return;
    };
    if name.ends_with(".prisma") {
        if let Some(found) = DATASOURCE.captures(&text) {
            let database = match provider(&found[1]) {
                Database::MySql => Database::MySqlDriver,
                other => other,
            };
            let folder = file.parent().and_then(|folder| folder.strip_prefix(root).ok());
            let folder = folder.map_or_default(|folder| folder.to_string_lossy().replace('\\', "/"));
            settings.schemas.push((folder, database));
        }
        let fields = NUMBER_FIELD.captures_iter(&text);
        settings.numbers.extend(fields.map(|found| found[1].to_string()));
    } else if is_compose {
        for found in IMAGE.captures_iter(&text) {
            let image = &found[1];
            settings.mariadb |= image.contains("mariadb");
            settings.mysql |= image.contains("mysql");
            settings.cockroach |= image.contains("cockroach");
        }
    } else {
        settings.desktop |= text.contains("\"electron\"") || text.contains("\"@tauri-apps/api\"");
    }
}

fn walk(settings: &mut Settings, root: &Path, folder: &Path, depth: usize) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        if path.is_dir() {
            if depth < 4 && name != "node_modules" && !name.starts_with('.') {
                walk(settings, root, &path, depth + 1);
            }
        } else {
            read_file(settings, root, &path);
        }
    }
}

pub fn settings(root: &Path) -> Settings {
    let mut settings = Settings::default();
    walk(&mut settings, root, root, 0);
    settings
}
