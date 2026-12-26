//! Whether a type check has to ask for global diagnostics, which makes the compiler check every file of the program.
use crate::typescript::support::kept::Kept;
use crate::typescript::with_parsed;
use oxc_ast::ast::VariableDeclaration;
use oxc_ast_visit::Visit;
use oxc_ast_visit::walk::walk_variable_declaration;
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
fn lib_matches(options: &Value, pattern: &Regex) -> Option<bool> {
    let libs = options["lib"].as_array()?;
    Some(
        libs.iter()
            .filter_map(Value::as_str)
            .any(|lib| pattern.is_match(lib.rsplit('/').next().unwrap_or(lib))),
    )
}

/// A file whose `using` the compiler would check. Declaration files are left out: `using` is an error in them, and
/// parsing every installed one costs more than the check it saves. The compiler's bundled files are not on disk.
pub(super) fn holds_source(file: &str) -> bool {
    if file.starts_with("bundled:") || [".d.ts", ".d.mts", ".d.cts"].iter().any(|end| file.ends_with(end)) {
        return false;
    }
    let extension = Path::new(file)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();
    matches!(extension, "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs")
}

/// The text as the compiler reads it: UTF-16 by its byte order mark, else UTF-8.
pub(super) fn decoded(bytes: &[u8]) -> String {
    let units = |order: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| order([pair[0], pair[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xff, 0xfe, ..] => units(u16::from_le_bytes),
        [0xfe, 0xff, ..] => units(u16::from_be_bytes),
        _ => String::from_utf8_lossy(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)).into_owned(),
    }
}

static KEPT: Kept<bool> = Kept::new();

struct Using(bool);

impl<'a> Visit<'a> for Using {
    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        self.0 = self.0 || declaration.kind.is_using();
        walk_variable_declaration(self, declaration);
    }
}

/// Whether the file declares a `using`; a file that cannot be read or parsed counts as one that does. The keyword
/// cannot be written with escapes, so a text without the word is not parsed.
pub(super) fn declares_using(file: &str) -> bool {
    KEPT.of(file, || std::fs::read(file).ok().map(|bytes| holds_using(file, &bytes)))
        .unwrap_or(true)
}

fn holds_using(file: &str, bytes: &[u8]) -> bool {
    let text = decoded(bytes);
    text.contains("using")
        && with_parsed(file, &text, |parsed| {
            let mut using = Using(false);
            if !parsed.panicked {
                using.visit_program(parsed.program);
            }
            using.0 || parsed.panicked || !parsed.errors.is_empty()
        })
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
    !disposables
        && files
            .iter()
            .filter(|file| holds_source(file))
            .any(|file| declares_using(file))
}

#[cfg(test)]
mod tests;
