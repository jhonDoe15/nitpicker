//! The `lombok.config` keys the engine models, read as Lombok reads them: from the `lombok.config` files of the
//! source file's folder and its parents up to one with `config.stopBubbling = true`, the nearest file winning and a
//! later line winning inside a file, keys in any case. A file that imports another, or cannot be read, makes every key
//! unknown (imports are not followed).
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

/// What Lombok's `@NonNull` writes at the start of a method for each annotated parameter.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum NullCheck {
    /// `if (x == null) throw new NullPointerException(...)` or `IllegalArgumentException`.
    Throw,
    /// `assert`, `Objects.requireNonNull` or `Preconditions.checkNotNull`: not modelled.
    Other,
}

/// One `lombok.config` file: its settings in order (`None` for `clear`), whether it stops bubbling, whether it imports.
struct File {
    settings: Vec<(String, Option<String>)>,
    stop: bool,
    imports: bool,
}

/// A folder's `lombok.config`: none when there is none, `Some(None)` when it cannot be read.
fn read(file: &Path) -> Option<Option<File>> {
    if !file.is_file() {
        return None;
    }
    let Ok(text) = std::fs::read_to_string(file) else {
        return Some(None);
    };
    let mut found = File {
        settings: Vec::new(),
        stop: false,
        imports: false,
    };
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with("import ") || line.starts_with("import\t") {
            found.imports = true;
        } else if let Some(cleared) = line
            .strip_prefix("clear")
            .filter(|rest| rest.starts_with(char::is_whitespace))
        {
            let key = cleared.trim().to_ascii_lowercase();
            if key == "config.stopbubbling" {
                found.stop = false;
            }
            found.settings.push((key, None));
        } else if let Some((key, value)) = line.split_once('=') {
            let (key, value) = (key.trim().to_ascii_lowercase(), value.trim());
            if key == "config.stopbubbling" {
                found.stop = value.eq_ignore_ascii_case("true");
            } else if !key.ends_with(['+', '-']) {
                found.settings.push((key, Some(value.to_string())));
            }
        }
    }
    Some(Some(found))
}

/// The settings that apply in a folder, by key; none when a file imports another.
type Settings = Option<HashMap<String, String>>;

static CACHE: LazyLock<Mutex<HashMap<PathBuf, Settings>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn settings(folder: &Path) -> Settings {
    let mut files = Vec::new();
    let mut at = Some(folder);
    while let Some(directory) = at {
        if let Some(found) = read(&directory.join("lombok.config")) {
            let found = found?;
            let stop = found.stop;
            files.push(found);
            if stop {
                break;
            }
        }
        at = directory.parent();
    }
    let mut values = HashMap::new();
    for file in files.iter().rev() {
        if file.imports {
            return None;
        }
        for (key, value) in &file.settings {
            match value {
                Some(value) => values.insert(key.clone(), value.clone()),
                None => values.remove(key),
            };
        }
    }
    Some(values)
}

/// The value a key has for a source file: `Ok(None)` when no file sets it; `Err` when the engine cannot tell.
fn value(source: &str, key: &str) -> Result<Option<String>, ()> {
    let absolute = std::fs::canonicalize(source).unwrap_or_else(|_| PathBuf::from(source));
    let folder = absolute.parent().ok_or(())?.to_path_buf();
    let mut cache = CACHE.lock().map_err(|_| ())?;
    let known = cache.entry(folder.clone()).or_insert_with(|| settings(&folder));
    known
        .as_ref()
        .map(|values| values.get(&key.to_ascii_lowercase()).cloned())
        .ok_or(())
}

/// Lombok's enum parsing: the name as written, else camel case turned into upper snake case.
fn enum_value(value: &str) -> String {
    let mut snake = String::new();
    for (at, character) in value.chars().enumerate() {
        if character.is_uppercase() && at > 0 {
            snake.push('_');
        }
        snake.extend(character.to_uppercase());
    }
    snake
}

/// The null check Lombok writes for the source file (`lombok.nonNull.exceptionType`); none when unknown.
pub fn null_check(source: &str) -> Option<NullCheck> {
    let Some(value) = value(source, "lombok.nonNull.exceptionType").ok()? else {
        return Some(NullCheck::Throw);
    };
    let named = |name: &str| value == name || enum_value(&value) == name;
    if named("NULL_POINTER_EXCEPTION") || named("ILLEGAL_ARGUMENT_EXCEPTION") {
        Some(NullCheck::Throw)
    } else if named("ASSERTION") || named("JDK") || named("GUAVA") {
        Some(NullCheck::Other)
    } else {
        None
    }
}

/// The class the configured null check calls by its full name: `Objects` for `JDK`, `Preconditions` for `Guava`.
pub fn null_check_class(source: &str) -> Option<&'static str> {
    let value = value(source, "lombok.nonNull.exceptionType").ok()??;
    let named = |name: &str| value == name || enum_value(&value) == name;
    if named("JDK") {
        Some("java.util.Objects")
    } else if named("GUAVA") {
        Some("com.google.common.base.Preconditions")
    } else {
        None
    }
}

/// Whether Lombok puts `@SuppressWarnings("all")` on the members it writes (`lombok.addSuppressWarnings`, default
/// true); none when unknown.
pub fn suppresses_warnings(source: &str) -> Option<bool> {
    match value(source, "lombok.addSuppressWarnings").ok()? {
        None => Some(true),
        Some(value) if value.eq_ignore_ascii_case("true") => Some(true),
        Some(value) if value.eq_ignore_ascii_case("false") => Some(false),
        Some(_) => None,
    }
}
