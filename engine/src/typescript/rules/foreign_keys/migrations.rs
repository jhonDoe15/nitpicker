//! `isMigrationFile` of `shared/hygiene/migrations/migration-files.mts`, for a path relative to a project root.
use regex::Regex;
use std::sync::LazyLock;

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("pattern")
}

static FLYWAY: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^V[0-9]+(?:[._][0-9]+)*__[^/]+\.(?:sql|java|kt|groovy|scala)$"));
static NUMBERED: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^[0-9]+(?:[-_][0-9]+)*[-_][^/]*\.(?:[cm]?[jt]s|sql|go)$"));
static MIKRO_ORM: LazyLock<Regex> = LazyLock::new(|| pattern(r"^Migration[0-9]{14}(?:_[0-9A-Za-z_]+)?\.[cm]?[jt]s$"));
static PRISMA: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(?:[^\n\r\x{2028}\x{2029}]*/)?migrations/[0-9]{14}_[^/]+/migration\.sql$"));
static NOT_A_MIGRATION: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\.(?:test|spec)\.[cm]?[jt]s$|\.d\.[cm]?ts$|_test\.go$"));
static SCRIPT: LazyLock<Regex> = LazyLock::new(|| pattern(r"\.(?:sql|[cm]?[jt]s|py|java|kt|go)$"));
static CHANGELOG: LazyLock<Regex> = LazyLock::new(|| pattern(r"\.(?:sql|xml|ya?ml)$"));
static DJANGO_NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[0-9]{4}_[0-9A-Za-z_]+\.py$"));

const ORDERED_FOLDERS: [&str; 3] = ["migrations", "migration", "drizzle"];
const MIGRATION_FOLDERS: [&str; 4] = ["migrations", "migration", "drizzle", "migrate"];
const CHANGELOG_FOLDERS: [&str; 2] = ["changelog", "changelogs"];

/// `path.posix.dirname` and `basename` of a relative path without a trailing slash.
fn split(file: &str) -> (&str, &str) {
    file.rsplit_once('/').map_or((".", file), |(folder, base)| {
        (if folder.is_empty() { "/" } else { folder }, base)
    })
}

fn basename(folder: &str) -> &str {
    split(folder).1
}

fn ordered_migration(file: &str) -> bool {
    if PRISMA.is_match(file) {
        return true;
    }
    let (folder, base) = split(file);
    if FLYWAY.is_match(base) {
        return true;
    }
    ORDERED_FOLDERS.contains(&basename(folder).to_lowercase().as_str())
        && !NOT_A_MIGRATION.is_match(base)
        && (MIKRO_ORM.is_match(base) || NUMBERED.is_match(base))
}

fn graph_candidate(file: &str) -> bool {
    let (folder, base) = split(file);
    let folder_name = basename(folder);
    if folder_name == "versions" && base.ends_with(".py") && !base.starts_with("__") {
        return true;
    }
    folder_name == "migrations" && DJANGO_NAME.is_match(base)
}

fn in_changelog_folder(file: &str) -> bool {
    split(file)
        .0
        .split('/')
        .any(|segment| CHANGELOG_FOLDERS.contains(&segment.to_lowercase().as_str()))
}

pub fn is_migration_file(file: &str) -> bool {
    let (folder, base) = split(file);
    if NOT_A_MIGRATION.is_match(base) {
        return false;
    }
    if ordered_migration(file) || graph_candidate(file) {
        return true;
    }
    if CHANGELOG.is_match(base) && (in_changelog_folder(file) || base.to_lowercase().contains("changelog")) {
        return true;
    }
    SCRIPT.is_match(base) && MIGRATION_FOLDERS.contains(&basename(folder))
}
