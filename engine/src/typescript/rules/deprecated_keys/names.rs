//! The names that may be deprecated somewhere in the program, read from the text of its files. The compiler is only
//! asked about object literals with such a key. A name this misses leaves a report in place, and one too many
//! costs a question. The compiler's own libraries are left out: their unions are not written as object literals.
use crate::typescript::rules::typed::types::Types;
use crate::typescript::support::kept::Kept;
use regex::bytes::Regex;
use std::collections::HashSet;
use std::sync::{Arc, LazyLock};

/// The rest of the comment, further comments, and what stands before the `:`, `(` or `=` of the declaration.
static DECLARED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"@deprecated(?s-u:.*?)\*/((?-u:\s|/\*(?s:.*?)\*/|//[^\n]*\n)*)([^:(={};,<]{1,200})").expect("pattern")
});
static WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""([^"\n]+)"|'([^'\n]+)'|([\p{ID_Continue}$]+)"#).expect("pattern"));

static KEPT: Kept<Arc<[String]>> = Kept::new();

#[derive(Default)]
pub struct Names {
    read: bool,
    found: HashSet<String>,
}

fn is_library(path: &str) -> bool {
    let mut parts = path.rsplit('/');
    let is_named = parts
        .next()
        .is_some_and(|name| name.starts_with("lib.") && name.ends_with(".d.ts"));
    is_named && parts.next().is_some_and(|folder| folder == "lib" || folder == "libs")
}

fn names_in(text: &[u8]) -> impl Iterator<Item = String> + '_ {
    let declared = DECLARED
        .captures_iter(text)
        .filter_map(|found| found.get(2))
        .map(|place| place.as_bytes());
    declared
        .flat_map(|before| WORD.captures_iter(before))
        .filter_map(|word| word.iter().skip(1).flatten().next())
        .map(|word| String::from_utf8_lossy(word.as_bytes()).into_owned())
}

fn names_of(file: &str) -> Arc<[String]> {
    KEPT.of(file, || Some(names_in(&std::fs::read(file).ok()?).collect()))
        .unwrap_or_default()
}

impl Names {
    pub fn read(&mut self, types: &Types) {
        if self.read {
            return;
        }
        self.read = true;
        for file in types.session.files.iter().filter(|file| !is_library(file)) {
            self.found.extend(names_of(file).iter().cloned());
        }
    }

    pub fn has(&self, name: &str) -> bool {
        self.found.contains(name)
    }
}

#[cfg(test)]
mod tests {
    use super::{is_library, names_in};

    #[test]
    fn takes_the_name_after_the_comment() {
        let text = "/** @deprecated */ one: 1;\n/**\n * @deprecated use b\n * @see b\n */\n// note\n/* more */ readonly 'two'?: 2;\n/** @deprecated */\nthree(): void;\n/** kept */ four: 4;";
        let names: Vec<String> = names_in(text.as_bytes()).collect();
        assert_eq!(names, ["one", "readonly", "two", "three"]);
    }

    #[test]
    fn takes_quoted_and_numeric_names_whole() {
        let names: Vec<String> = names_in(
            b"/** @deprecated */ 'aria-label': 1;\n/** @deprecated */ [\"a b\"]: 1;\n/** @deprecated */ 0: 1;",
        )
        .collect();
        assert_eq!(names, ["aria-label", "a b", "0"]);
    }

    #[test]
    fn leaves_out_only_the_libraries_of_the_compiler() {
        assert!(is_library("bundled:///libs/lib.dom.d.ts"));
        assert!(is_library("/app/node_modules/typescript/lib/lib.es5.d.ts"));
        assert!(!is_library("/app/src/lib.types.d.ts"));
    }

    #[test]
    fn reads_bytes_that_are_not_utf8() {
        let names: Vec<String> = names_in(b"\xff/** @deprecated \xff */ one: 1").collect();
        assert_eq!(names, ["one"]);
    }
}
