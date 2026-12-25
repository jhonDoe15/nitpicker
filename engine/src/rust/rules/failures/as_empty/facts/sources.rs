use super::migrations::keys_built_in;
use super::unique::{Keys, learn, table_key};
use std::path::{Path, PathBuf};

const MOST_FILES: usize = 2_000;
const DEEPEST: usize = 8;
const STATEMENTS: &[&str] = &[
    "CREATE TABLE",
    "CREATE UNIQUE INDEX",
    "create table",
    "create unique index",
];
const NOT_OURS: &[&str] = &["target", "node_modules", "vendor"];
const BESIDE: &[&str] = &[
    "database",
    "db",
    "migration",
    "migrations",
    "schema",
    "sql",
    "supabase",
    "prisma",
];

fn statements(source: &str) -> Vec<String> {
    let source = source.replace("\\\n", " ");
    let starts = STATEMENTS
        .iter()
        .flat_map(|sign| source.match_indices(sign))
        .map(|(at, _)| at);
    let of = |at: usize| {
        let rest = &source[at..];
        let ends = ["\"#", "\",", "\")", "\";", "\"\n"]
            .iter()
            .filter_map(|end| rest.find(end));
        rest[..ends.min().unwrap_or(rest.len())].to_string()
    };
    starts.map(of).collect()
}

fn root_of(file: &str) -> Option<&Path> {
    Path::new(file)
        .ancestors()
        .skip(1)
        .filter(|folder| folder.join("Cargo.toml").is_file())
        .last()
}

fn named(folder: &Path) -> &Path {
    if folder.as_os_str().is_empty() {
        Path::new(".")
    } else {
        folder
    }
}

pub fn places_of(file: &str) -> Vec<PathBuf> {
    let Some(root) = root_of(file).map(named) else {
        return Vec::new();
    };
    let mut found = vec![root.to_path_buf()];
    let Ok(whole) = root.canonicalize() else { return found };
    match whole.ancestors().find(|folder| folder.join(".git").exists()) {
        Some(repository) if repository != whole => found.push(repository.to_path_buf()),
        Some(_) => {}
        None => {
            let beside = whole
                .parent()
                .into_iter()
                .flat_map(|outer| BESIDE.iter().map(|name| outer.join(name)));
            found.extend(beside.filter(|folder| folder.is_dir()));
        }
    }
    found
}

fn table_of_model<'a>(path: &'a Path, source: &'a str) -> Option<(&'a str, &'a str)> {
    let (_, rest) = source.split_once("table_name = \"")?;
    let stem = path.file_stem()?.to_str()?;
    let model = if stem == "mod" {
        path.parent()?.file_name()?.to_str()?
    } else {
        stem
    };
    Some((model, rest.split('"').next()?))
}

pub fn keys_below(root: &Path) -> Keys {
    let is_ours = |entry: &walkdir::DirEntry| {
        let name = entry.file_name().to_string_lossy();
        entry.depth() == 0 || !name.starts_with('.') && !NOT_OURS.contains(&name.as_ref())
    };
    let entries = walkdir::WalkDir::new(root)
        .max_depth(DEEPEST)
        .into_iter()
        .filter_entry(is_ours);
    let paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(walkdir::DirEntry::into_path)
        .collect();
    let ending = |wanted: &'static str| {
        paths
            .iter()
            .filter(move |path| path.extension().is_some_and(|end| end == wanted))
            .take(MOST_FILES)
    };
    let read = |path: &PathBuf| std::fs::read_to_string(path).unwrap_or_default();
    let (mut known, mut models) = (Keys::new(), Vec::new());
    ending("sql").for_each(|path| learn(&read(path), &mut known));
    for path in ending("rs") {
        let source = read(path);
        statements(&source)
            .iter()
            .for_each(|statement| learn(statement, &mut known));
        for (table, keys) in keys_built_in(&source) {
            known.entry(table_key(&table)).or_default().extend(keys);
        }
        models.extend(table_of_model(path, &source).map(|(model, table)| (table_key(model), table_key(table))));
    }
    for (model, table) in models {
        if let Some(keys) = known.get(&table).filter(|_| model != table).cloned() {
            known.insert(model, keys);
        }
    }
    known
}

#[cfg(test)]
mod tests {
    use super::{keys_below, places_of, root_of, statements};
    use crate::rust::rules::failures::as_empty::facts::unique::{Keys, UniqueKeys, learn};
    use std::collections::HashSet;
    use std::path::Path;

    #[test]
    fn unique_keys_are_read_from_statements_in_rust_code() {
        let mut known = Keys::new();
        let source = "db.execute(\"CREATE TABLE IF NOT EXISTS users (name TEXT PRIMARY KEY, \\\n role TEXT);\");\n\
                      const B: &str = r#\"CREATE TABLE \"teams\" (id TEXT, slug TEXT UNIQUE)\"#;";
        statements(source)
            .iter()
            .for_each(|statement| learn(statement, &mut known));
        assert_eq!(known["user"], [["name"]]);
        assert_eq!(known["team"], [["slug"]]);
    }

    #[test]
    fn unique_keys_are_found_for_a_file_named_from_the_project_folder() {
        assert_eq!(root_of("src/lib.rs"), Some(Path::new("")));
        let places = places_of("src/lib.rs");
        assert_eq!(places[0], Path::new("."));
        assert!(!keys_below(&places[0]).is_empty());
    }

    fn is_refused(name: &str, files: &[(&str, &str)], table: &str) -> bool {
        let root = std::env::temp_dir().join(format!("nitpicker-unique-{}-{name}", std::process::id()));
        for (path, text) in files {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
            std::fs::write(path, text).expect("file");
        }
        let asked: HashSet<String> = ["package".into(), "id".into(), "version".into()].into();
        let file = root.join("backend/src/lib.rs").to_string_lossy().into_owned();
        let found = UniqueKeys::default().refuse(&file, &[table.to_string()], &asked);
        std::fs::remove_dir_all(&root).ok();
        found
    }

    const SQL: &str = "CREATE TABLE versions (package_id BIGINT, version TEXT, UNIQUE(package_id, version));";

    #[test]
    fn unique_keys_are_found_beside_the_cargo_folder() {
        let cargo = ("backend/Cargo.toml", "[package]\n");
        let sql = ("database/migrations/1.sql", SQL);
        assert!(is_refused("beside", &[cargo, sql], "versions"));
        assert!(is_refused(
            "repository",
            &[cargo, (".git/HEAD", ""), ("infra/pg/1.sql", SQL)],
            "versions"
        ));
        assert!(!is_refused("elsewhere", &[cargo, ("infra/pg/1.sql", SQL)], "versions"));
        let own = (
            "backend/1.sql",
            "CREATE TABLE versions (package_id BIGINT, version TEXT);",
        );
        assert!(!is_refused("own", &[cargo, own, sql], "versions"));
    }

    #[test]
    fn the_table_of_a_model_is_read_from_its_file() {
        let cargo = ("backend/Cargo.toml", "[package]\n");
        let sql = ("backend/1.sql", SQL);
        let model = (
            "backend/src/release.rs",
            "#[sea_orm(table_name = \"versions\")]\npub struct Model {}\n",
        );
        assert!(is_refused("model", &[cargo, sql, model], "release"));
        assert!(!is_refused("no-model", &[cargo, sql], "release"));
    }
}
