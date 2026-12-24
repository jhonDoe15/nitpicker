use super::scope::{self, Config};
use regex::Regex;
use std::sync::LazyLock;

const OTHERS: [&str; 10] = [
    "hsqldb",
    "derby",
    "db2",
    "mysql",
    "mariadb",
    "sqlite",
    "h2",
    "oracle",
    "sqlserver",
    "mssql",
];

static CONFIG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(^|/)(package\.json|pom\.xml|build\.gradle(\.kts)?|Cargo\.toml|go\.mod|",
        r"[^/]*\.versions\.toml|[^/]*\.prisma|persistence\.xml|hibernate\.properties|",
        r"application[^/]*\.(properties|ya?ml|conf)|flyway\.(conf|toml))$",
    ))
    .expect("pattern")
});
static POSTGRES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"org\.postgresql|jdbc:postgresql:|r2dbc:postgresql:|provider\s*=\s*"(postgresql|postgres|"#,
        r#"cockroachdb)"|"(pg|pg-promise|postgres|@neondatabase/serverless|@vercel/postgres|"#,
        r#"slonik)"\s*:|jackc/pgx|lib/pq|gorm\.io/driver/postgres|sqlx[^\n]*"postgres"|"#,
        r#"tokio-postgres"#,
    )).expect("pattern")
});
static OTHER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"mysql-connector|org\.mariadb|jdbc:(mysql|mariadb|sqlserver|oracle|sqlite):|"#,
        r#"provider\s*=\s*"(mysql|sqlite|sqlserver)"|"(mysql2?|mariadb|better-sqlite3|mssql)"\s*:|"#,
        r#"go-sql-driver/mysql|sqlx[^\n]*"(mysql|sqlite)"|"@planetscale/database"|"#,
        r#"com\.oracle|ojdbc|org\.hsqldb|jdbc:hsqldb:"#,
    )).expect("pattern")
});
static POSTGRES_SQL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(bigserial|serial|jsonb|timestamptz|create\s+extension|bytea)\b|::[a-z]|\$\$",
    )
    .expect("pattern")
});
static OTHER_SQL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)`|\bauto_increment\b|\bengine\s*=|\bautoincrement\b|\bnvarchar\b|\bidentity\s*\(\s*-?\d+\s*,",
    )
    .expect("pattern")
});

static COMMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)/\*.*?\*/|--[^\n]*|'(?:[^']|'')*'").expect("pattern"));

pub fn is_config(path: &str) -> bool {
    !super::layout::in_tests(path) && !path.contains("src/test/") && CONFIG.is_match(path)
}

pub fn declared(configs: &[Config], path: &str) -> Option<bool> {
    let names = |config: &Config| POSTGRES.is_match(&config.text) || OTHER.is_match(&config.text);
    let mut near = scope::nearest(configs, path, names);
    if near.is_empty() {
        near = configs.iter().collect();
    }
    let postgres = near.iter().any(|config| POSTGRES.is_match(&config.text));
    let other = near.iter().any(|config| OTHER.is_match(&config.text));
    (postgres != other).then_some(postgres)
}

pub fn postgres(path: &str, sql: &[&str], declared: Option<bool>) -> bool {
    let folders: Vec<String> = path.split('/').map(str::to_lowercase).collect();
    if folders
        .iter()
        .any(|folder| matches!(folder.as_str(), "postgres" | "postgresql"))
    {
        return true;
    }
    let code: Vec<_> = sql
        .iter()
        .map(|text| COMMENT.replace_all(text, " "))
        .collect();
    if folders
        .iter()
        .any(|folder| OTHERS.contains(&folder.as_str()))
        || code.iter().any(|text| OTHER_SQL.is_match(text))
    {
        return false;
    }
    declared.unwrap_or_else(|| code.iter().any(|text| POSTGRES_SQL.is_match(text)))
}
