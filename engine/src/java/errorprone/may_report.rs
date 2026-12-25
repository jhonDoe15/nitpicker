//! Which Error Prone checks that the engine does not run can report in a file. Each check has a precondition,
//! written from its matchers in Error Prone 2.50.0, that holds whenever Error Prone could report it in the file; it may
//! hold more often. A Java run starts Error Prone only for the files and checks where a precondition holds.
//!
//! A check matched on a class by its name needs the class on the class path or in the sources, since javac loads it
//! there. An annotation that Error Prone looks for by name on a member of a class file is different: javac keeps the
//! annotation even when its class is not on the class path, so such checks can report in any file.
use super::Context;

/// No check is left: every check a Java run enables runs on the engine. A new one that does not gets a variant here.
pub enum Gate {}

/// The checks of Error Prone 2.50.0 that Java runs enable and the engine does not run, with their preconditions.
pub const PRECONDITIONS: &[(&str, Gate)] = &[];

fn identifier_part(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_' || character == '$'
}

pub(super) fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at]
            .chars()
            .next_back()
            .is_none_or(|character| !identifier_part(character));
        let after = text[at + word.len()..]
            .chars()
            .next()
            .is_none_or(|character| !identifier_part(character));
        before && after
    })
}

/// Whether the text spells any of the words as a whole word, in one pass over its identifier runs.
pub(super) fn has_any_word(text: &str, words: &std::collections::HashSet<String>) -> bool {
    let (plain, other): (Vec<&String>, Vec<&String>) = words.iter().partition(|word| word.chars().all(identifier_part));
    !plain.is_empty()
        && text
            .split(|character: char| !identifier_part(character))
            .any(|run| !run.is_empty() && words.contains(run))
        || other.iter().any(|word| has_word(text, word))
}

fn holds(gate: &Gate, _context: &Context) -> bool {
    match *gate {}
}

/// The checks of the list that may report in the file; a check without a precondition may report anywhere.
pub fn may_report(checks: &[&str], context: &Context) -> Vec<String> {
    checks
        .iter()
        .filter(|check| {
            PRECONDITIONS
                .iter()
                .find(|(name, _)| name == *check)
                .is_none_or(|(_, gate)| holds(gate, context))
        })
        .map(|check| check.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_match_whole() {
        assert!(has_word("x = switch (y) {", "switch"));
        assert!(!has_word("int switcher = 1; mySwitch();", "switch"));
        assert!(!has_word("String$switch", "switch"));
        let words: std::collections::HashSet<String> =
            ["old", "caf\u{e9}"].iter().map(|word| word.to_string()).collect();
        assert!(has_any_word("x.old();", &words));
        assert!(!has_any_word("x.older(); bold; old$", &words));
        assert!(has_any_word("int caf\u{e9} = 1;", &words));
    }

    #[test]
    fn null_annotation_names_match_whole_and_the_non_null_list_wins() {
        use super::super::null_check_gate::{non_null, nullable};
        for name in [
            "NonNull",
            "RecentlyNonNull",
            "NonNullDecl",
            "RecentlyNonNullType",
            "NotNull",
            "Nonnull",
        ] {
            assert!(non_null(name) && !nullable(name), "{name}");
        }
        for name in [
            "Nullable",
            "RecentlyNullable",
            "NullableDecl",
            "NullableType",
            "CheckForNull",
            "PolyNull",
            "MonotonicNonNull",
            "MonotonicNonNullDecl",
            "ProtoMethodMayReturnNull",
            "ProtoMethodAcceptsNullParameter",
            "ProtoPassThroughNullness",
        ] {
            assert!(nullable(name) && !non_null(name), "{name}");
        }
        for name in [
            "NonNullable",
            "NotNullable",
            "Recently",
            "NonNullDeclType",
            "RecentlyNotNull",
            "nonnull",
            "Nullables",
            "NonNullFields",
        ] {
            assert!(!non_null(name) && !nullable(name), "{name}");
        }
    }

    fn names(json: &serde_json::Value, key: &str) -> Vec<String> {
        json[key]
            .as_array()
            .expect("list")
            .iter()
            .map(|name| name.as_str().expect("name").to_string())
            .collect()
    }

    /// Every check a Java run enables and the engine does not run has a precondition, and each precondition is for
    /// an enabled check.
    #[test]
    fn every_check_left_to_error_prone_has_a_precondition() {
        let checks: serde_json::Value =
            serde_json::from_str(include_str!("../../../../languages/java/gradle/errorprone/checks.json"))
                .expect("json");
        let ported: Vec<String> = serde_json::from_str(include_str!(
            "../../../../languages/java/gradle/errorprone/engine-checks.json"
        ))
        .expect("json");
        let off: Vec<String> = [names(&checks, "defaultOff"), names(&checks, "disable")].concat();
        let enabled: Vec<String> = names(&checks, "reviewedChecks")
            .into_iter()
            .filter(|name| !off.contains(name))
            .collect();
        let missing: Vec<&String> = enabled
            .iter()
            .filter(|name| !ported.contains(name) && !PRECONDITIONS.iter().any(|(check, _)| check == name))
            .collect();
        assert!(missing.is_empty(), "no precondition: {missing:?}");
        let unknown: Vec<&str> = PRECONDITIONS
            .iter()
            .map(|(check, _)| *check)
            .filter(|check| !enabled.iter().any(|name| name == check))
            .collect();
        assert!(unknown.is_empty(), "not enabled: {unknown:?}");
    }

    #[test]
    fn each_check_has_one_precondition() {
        let mut names: Vec<&str> = PRECONDITIONS.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        let count = names.len();
        names.dedup();
        assert_eq!(names.len(), count);
    }
}
