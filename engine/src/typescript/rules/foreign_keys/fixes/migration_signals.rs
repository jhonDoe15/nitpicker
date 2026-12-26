//! `hasMigrationSignal` (`fixes/foreign-keys/migration-signals.mts`): the project builds its schema from migrations, as
//! the file itself, a script or package of a `package.json` above it, or an ORM config beside one says.
use crate::engine::encoding::read_typescript;
use crate::typescript::rules::tree_sitter::grammar::ancestor_directories;
use crate::typescript::rules::tree_sitter::unknown_field::directory_of;
use regex::Regex;
use serde_json::Value;
use std::path::Path;
use std::sync::LazyLock;

const MIGRATION_PACKAGE: &str = "@mikro-orm/migrations";
const CONFIG_NAMES: &[&str] = &["data-source", "ormconfig", "mikro-orm.config", "typeorm.config"];
const CONFIG_EXTENSIONS: &[&str] = &["ts", "mts", "js", "mjs", "cjs", "json"];
const CONFIG_FOLDERS: &[&str] = &["", "src"];

static SCRIPT_SIGNAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"migration|drizzle-kit\s+(?:generate|migrate)|schema:log").expect("pattern"));
static CONFIG_SIGNAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b)migrations[A-Za-z0-9_]*\s*[:,}]|synchronize\s*:\s*false").expect("pattern"));

/// A manifest that cannot be read counts, since nothing says the project has no migrations.
fn manifest_signals(text: &str) -> bool {
    let Ok(manifest) = serde_json::from_str::<Value>(text) else {
        return true;
    };
    let section = |name: &str| manifest.get(name).and_then(Value::as_object);
    if !(manifest.is_object() || manifest.is_array()) {
        return true;
    }
    let runs_migrations = section("scripts").is_some_and(|scripts| {
        scripts
            .values()
            .any(|script| script.as_str().is_some_and(|script| SCRIPT_SIGNAL.is_match(script)))
    });
    runs_migrations
        || ["dependencies", "devDependencies"]
            .iter()
            .any(|name| section(name).is_some_and(|entries| entries.contains_key(MIGRATION_PACKAGE)))
}

fn config_signals(folder: &Path) -> bool {
    CONFIG_FOLDERS.iter().any(|below| {
        CONFIG_NAMES.iter().any(|name| {
            CONFIG_EXTENSIONS.iter().any(|extension| {
                read_typescript(folder.join(below).join(format!("{name}.{extension}")))
                    .is_ok_and(|text| CONFIG_SIGNAL.is_match(&text))
            })
        })
    })
}

pub fn has_migration_signal(path: &str, text: &str) -> bool {
    CONFIG_SIGNAL.is_match(text)
        || ancestor_directories(&directory_of(path)).iter().any(|directory| {
            let folder = Path::new(directory);
            read_typescript(folder.join("package.json"))
                .is_ok_and(|manifest| manifest_signals(&manifest) || config_signals(folder))
        })
}
