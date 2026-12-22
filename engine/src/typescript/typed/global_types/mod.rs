//! Whether a type check has to ask for global diagnostics, which makes the compiler check every file of the program.
use regex::Regex;
use serde_json::Value;
use std::path::Path;
use std::sync::LazyLock;

const ES2018: u64 = 5;
const ES_NEXT: u64 = 99;

static MODERN_LIB: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^lib\.(es20(1[89]|[2-9]\d)|esnext)(\.full)?\.d\.ts$").expect("pattern"));
static DISPOSABLE_LIB: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^lib\.esnext(\.full|\.disposable)?\.d\.ts$").expect("pattern"));
static USING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"\busing(?:\s|/\*(?s:.*?)\*/)+[$_\p{ID_Start}][$\p{ID_Continue}]*\s*[=:]",
        r"|\(\s*(?:await\s+)?using\s+[$\p{ID_Continue}]+\s+of\b",
    ))
    .expect("pattern")
});

fn lib_matches(options: &Value, pattern: &Regex) -> Option<bool> {
    let libs = options["lib"].as_array()?;
    Some(libs.iter().filter_map(Value::as_str).any(|lib| pattern.is_match(lib.rsplit('/').next().unwrap_or(lib))))
}

fn holds_source(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    let extension = Path::new(name).extension().and_then(|extension| extension.to_str()).unwrap_or_default();
    let declaration = [".d.ts", ".d.mts", ".d.cts"].iter().any(|end| name.ends_with(end));
    !declaration && matches!(extension, "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs")
}

fn declares_using(file: &str) -> bool {
    std::fs::read(file).map_or(true, |bytes| USING.is_match(&String::from_utf8_lossy(&bytes)))
}

/// A global diagnostic names a global type or value that the libraries lack. With libraries from ES2018 on, the only
/// ones left are the disposable types, which only a `using` declaration asks for.
pub(super) fn needed(options: &Value, files: &[String]) -> bool {
    let target = options["target"].as_u64();
    let replaced = options["noLib"] == true || options["libReplacement"] == true;
    let modern = lib_matches(options, &MODERN_LIB).unwrap_or_else(|| target.is_none_or(|target| target >= ES2018));
    if replaced || !modern {
        return true;
    }
    let disposables = lib_matches(options, &DISPOSABLE_LIB).unwrap_or(target == Some(ES_NEXT));
    !disposables && files.iter().filter(|file| holds_source(file)).any(|file| declares_using(file))
}

#[cfg(test)]
mod tests;
