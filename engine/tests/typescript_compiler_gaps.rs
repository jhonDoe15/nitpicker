//! Checker methods the ESLint-plugin code calls that the TypeScript compiler's API server does not offer. Each
//! one is used only by fixes, which run on the JavaScript compiler, so no check moved to the engine needs it.
//! A rule that starts calling one fails this test: derive the answer on the engine or keep it in a fix.
use std::path::{Path, PathBuf};

const NOT_ON_THE_API_SERVER: [&str; 4] = [
    "getSymbolsInScope",
    "getStringLiteralType",
    "getNumberLiteralType",
    "getFalseType",
];

const CALLERS: [&str; 5] = [
    "fixes/collections/reduce/type-proofs.mts getSymbolsInScope",
    "fixes/queries/joins/option-types.mts getStringLiteralType",
    "rules/support/array-items.mts getFalseType",
    "rules/support/array-items.mts getNumberLiteralType",
    "rules/support/array-items.mts getStringLiteralType",
];

/// What `rules/support/array-items.mts` exports that asks those questions: only fixes may import it.
const FIX_ONLY_EXPORTS: [&str; 2] = ["isNeverFalsyObject", "hasNeverFalsyItems"];

fn plugin() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../languages/typescript/preset/eslint-plugin")
}

fn sources(folder: &Path, root: &Path, found: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(folder).expect("plugin folder") {
        let path = entry.expect("entry").path();
        if path.file_name().is_some_and(|name| name == "node_modules") {
            continue;
        }
        if path.is_dir() {
            sources(&path, root, found);
        } else if path.to_string_lossy().ends_with(".mts") && !path.to_string_lossy().ends_with(".test.mts") {
            let relative = path
                .strip_prefix(root)
                .expect("inside")
                .to_string_lossy()
                .replace('\\', "/");
            found.push((relative, std::fs::read_to_string(&path).expect("source")));
        }
    }
}

fn plugin_sources() -> Vec<(String, String)> {
    let mut found = Vec::new();
    sources(&plugin(), &plugin(), &mut found);
    found
}

fn names(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + name.len()..].chars().next();
        !before.is_some_and(|letter| letter.is_alphanumeric() || letter == '_')
            && !after.is_some_and(|letter| letter.is_alphanumeric() || letter == '_')
    })
}

#[test]
fn only_known_code_asks_what_the_server_lacks() {
    let mut callers: Vec<String> = plugin_sources()
        .iter()
        .flat_map(|(file, text)| {
            NOT_ON_THE_API_SERVER
                .iter()
                .filter(|method| names(text, method))
                .map(move |method| format!("{file} {method}"))
        })
        .collect();
    callers.sort();
    assert_eq!(callers, CALLERS);
}

#[test]
fn only_fixes_use_the_falsy_value_helpers() {
    let importers: Vec<String> = plugin_sources()
        .into_iter()
        .filter(|(file, text)| {
            file != "rules/support/array-items.mts" && FIX_ONLY_EXPORTS.iter().any(|name| names(text, name))
        })
        .map(|(file, _)| file)
        .collect();
    let in_fixes = |file: &&String| file.split('/').any(|folder| folder == "fixes");
    assert!(importers.iter().any(|file| in_fixes(&file)), "{importers:?}");
    let outside: Vec<&String> = importers.iter().filter(|file| !in_fixes(file)).collect();
    assert!(outside.is_empty(), "{outside:?}");
}

#[test]
fn reads_a_name_only_as_a_whole_word() {
    assert!(names("checker.getFalseType()", "getFalseType"));
    assert!(!names("checker.getFalseTypeOf()", "getFalseType"));
    assert!(!names("mygetFalseType", "getFalseType"));
}
