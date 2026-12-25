use super::settings::Level;

const LOCAL: &[&str] = &["h2", "hsqldb", "derby"];
const WRAPPERS: &[&str] = &[
    "tc",
    "p6spy",
    "log4jdbc",
    "otel",
    "aws-wrapper",
    "datadog",
    "tracing",
    "opentracing",
];
const LIKE_POSTGRESQL: &[&str] = &["cockroach", "yugabyte", "redshift"];
const LIKE_MYSQL: &[&str] = &["mariadb", "tidb", "oceanbase", "polardb"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Database {
    PostgreSql,
    MySql,
    Other,
}

impl Database {
    pub fn loses(self, level: Level) -> bool {
        match (self, level) {
            (Database::Other, _) | (_, Level::Serializable | Level::Unknown) => false,
            (Database::PostgreSql, Level::RepeatableRead) => false,
            (Database::PostgreSql | Database::MySql, _) => true,
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Database::PostgreSql => "PostgreSQL",
            Database::MySql => "MySQL",
            Database::Other => "database",
        }
    }
}

pub fn database(value: &str) -> Option<Database> {
    let lower = value.to_ascii_lowercase();
    let url = &lower[lower.find("jdbc:")? + 5..];
    let mut parts = url.split(':').skip_while(|part| WRAPPERS.contains(part));
    let kind = parts.next()?.trim();
    match kind {
        "postgresql" | "pgsql" => Some(Database::PostgreSql),
        "mysql" => Some(Database::MySql),
        _ if LOCAL.contains(&kind) || kind.is_empty() || kind.starts_with('$') => None,
        _ => Some(Database::Other),
    }
}

pub fn demoted(database: Database, values: &[String]) -> bool {
    let named = |names: &[&str]| values.iter().any(|value| names.iter().any(|name| value.contains(name)));
    match database {
        Database::PostgreSql => named(LIKE_POSTGRESQL),
        Database::MySql => named(LIKE_MYSQL),
        Database::Other => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_that_name_a_database() {
        let known = [
            ("jdbc:postgresql://db/shop", Some(Database::PostgreSql)),
            ("${DB_URL:jdbc:mysql://db/shop}", Some(Database::MySql)),
            ("jdbc:tc:postgresql:16:///shop", Some(Database::PostgreSql)),
            ("jdbc:oracle:thin:@db", Some(Database::Other)),
            ("jdbc:h2:mem:shop", None),
            ("jdbc:${KIND}://db/shop", None),
            ("https://example.org", None),
        ];
        known
            .iter()
            .for_each(|(url, expected)| assert_eq!(database(url), *expected, "{url}"));
    }
}
