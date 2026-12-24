use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Runner {
    Flyway,
    FlywayCode,
    Prisma,
    Sqlx,
    Numbered,
    Code,
}

#[derive(Debug, Clone)]
pub struct Migration {
    pub path: String,
    pub set: String,
    pub name: String,
    pub version: Vec<u128>,
    pub runner: Runner,
}

const TEST_FOLDERS: [&str; 13] = [
    "__fixtures__",
    "inttest",
    "integration-test",
    "integrationtests",
    "test",
    "tests",
    "__tests__",
    "testdata",
    "fixtures",
    "testfixtures",
    "test-fixtures",
    "integrationtest",
    "e2e",
];
const ORDERED_FOLDERS: [&str; 4] = ["migrations", "migration", "drizzle", "migrate"];

fn version(text: &str) -> Vec<u128> {
    text.split(['.', '_', '-'])
        .map_while(|part| part.parse().ok())
        .collect()
}

fn leading_version(name: &str) -> Option<Vec<u128>> {
    let end =
        name.find(|next: char| !(next.is_ascii_digit() || matches!(next, '.' | '_' | '-')))?;
    let prefix = &name[..end];
    (prefix.starts_with(|next: char| next.is_ascii_digit()) && prefix.ends_with(['_', '-']))
        .then(|| version(prefix))
}

fn set_of(folders: &[&str]) -> String {
    let at = folders
        .iter()
        .rposition(|folder| matches!(*folder, "migrations" | "migration"));
    folders[..at.map_or(folders.len(), |at| at + 1)].join("/")
}

pub fn in_tests(path: &str) -> bool {
    path.rsplit('/')
        .skip(1)
        .any(|folder| TEST_FOLDERS.contains(&folder.to_lowercase().as_str()))
}

fn flyway(name: &str) -> Option<Vec<u128>> {
    let (stem, extension) = name.rsplit_once('.')?;
    let (number, _) = stem.strip_prefix('V')?.split_once("__")?;
    let parts = version(number);
    let known = ["sql", "java", "kt"].contains(&extension);
    (known && !parts.is_empty() && number.split(['.', '_']).count() == parts.len()).then_some(parts)
}

pub fn migration(path: &str) -> Option<Migration> {
    if in_tests(path) {
        return None;
    }
    let mut folders: Vec<&str> = path.split('/').collect();
    let name = folders.pop()?;
    let build = |set, name: &str, version, runner| {
        Some(Migration {
            path: path.to_string(),
            set,
            name: name.to_string(),
            version,
            runner,
        })
    };
    if let [.., "migrations", folder] = folders[..]
        && name == "migration.sql"
    {
        let parts = leading_version(folder)?;
        let set = folders[..folders.len() - 1].join("/");
        return build(set, folder, parts, Runner::Prisma);
    }
    if let Some(parts) = flyway(name) {
        let runner = if name.ends_with(".sql") {
            Runner::Flyway
        } else {
            Runner::FlywayCode
        };
        return build(set_of(&folders), name, parts, runner);
    }
    let folder = folders.last()?.to_lowercase();
    let script = [".sql", ".ts", ".js", ".mjs", ".cjs", ".go"]
        .iter()
        .any(|end| name.ends_with(end));
    let not_up = [
        ".down.sql",
        ".d.ts",
        ".test.ts",
        ".spec.ts",
        ".test.js",
        ".spec.js",
        "_test.go",
    ];
    if !ORDERED_FOLDERS.contains(&folder.as_str())
        || !script
        || not_up.iter().any(|end| name.ends_with(end))
    {
        return None;
    }
    let parts = name.strip_prefix("Migration").and_then(|rest| {
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        (digits.len() == 14).then(|| version(&digits))
    });
    let runner = if name.ends_with(".sql") {
        Runner::Numbered
    } else {
        Runner::Code
    };
    build(
        folders.join("/"),
        name,
        parts.or_else(|| leading_version(name))?,
        runner,
    )
}

pub fn order(left: &Migration, right: &Migration) -> Ordering {
    let length = left.version.len().max(right.version.len());
    let part = |version: &[u128], at| version.get(at).copied().unwrap_or(0);
    (0..length)
        .map(|at| part(&left.version, at).cmp(&part(&right.version, at)))
        .find(|found| found.is_ne())
        .unwrap_or_else(|| left.path.cmp(&right.path))
}
