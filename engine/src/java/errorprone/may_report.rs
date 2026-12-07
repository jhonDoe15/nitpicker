//! Which Error Prone checks that the engine does not run can report in a file. Each check has a precondition,
//! written from its matchers in Error Prone 2.50.0, that holds whenever Error Prone could report it in the file; it may
//! hold more often. A Java run starts Error Prone only for the files and checks where a precondition holds.
//!
//! A check matched on a class by its name needs the class on the class path or in the sources, since javac loads it
//! there. An annotation that Error Prone looks for by name on a member of a class file is different: javac keeps the
//! annotation even when its class is not on the class path, so such checks can report in any file.
use crate::engine::source::{SourceFile, children, walk};
use crate::java::types::index::TypeIndex;

pub enum Gate {
    /// Reports only in a compile with `-XepCompilingForAndroid` or similar, which a Java run never passes.
    Android,
    /// Can report in any file.
    Always,
    /// One of the classes is on the class path or in the sources.
    Types(&'static [&'static str]),
    /// The file holds one of the words, or one of the symbols.
    Text(&'static [&'static str]),
    /// The file declares a method of that name with one parameter, in any class (nested, local, anonymous, record, enum),
    /// or holds a unicode escape, which can spell the name. Error Prone's `EqualsBrokenForNull` only implements
    /// `matchMethod` and requires `Matchers.equalsMethodDeclaration()`: a method named `equals`, public, with one
    /// parameter of exact type `java.lang.Object`, returning `boolean` or `Boolean`. This gate keeps the name and the
    /// parameter count only, so it holds whenever the matcher can.
    Declares(&'static str),
    /// The file holds a name that a call to a method or constructor with an annotation named `InlineMe` spells.
    Inlined,
    /// A null check of the file (`x == null`, `x != null`, `requireNonNull(x)`) is one Error Prone's `RedundantNullCheck`
    /// could flag. That check decides per checked expression from its symbol: only an identifier, `this`, a field access,
    /// a call, `new` and `X.class` have one, and the symbol gets a row unless it is effectively nullable (a nullable
    /// annotation, a type variable, a local that is reassigned or not set from a literal or a call, a lambda parameter
    /// without a type) or lies outside a `@NullMarked` scope. `null_check_gate` classifies each null check this way,
    /// reading class files for members from the class path, and holds wherever it cannot tell.
    NullChecks,
}

const SWITCH: Gate = Gate::Text(&["switch"]);
const INSTANCEOF: Gate = Gate::Text(&["instanceof"]);
const COMPARED: Gate = Gate::Text(&["==", "!="]);
/// The checks of Error Prone 2.50.0 that Java runs enable and the engine does not run, with their preconditions.
pub const PRECONDITIONS: &[(&str, Gate)] = &[
    ("BundleDeserializationCast", Gate::Android),
    ("MislabeledAndroidString", Gate::Android),
    ("UnsafeWildcard", Gate::Always),
    ("InlineMeInliner", Gate::Inlined),
    ("NullArgumentForNonNullParameter", Gate::Always),
    ("Immutable", Gate::Always),
    ("AutoValueBoxedValues", Gate::Types(&["com.google.auto.value.AutoValue"])),
    (
        "MisformattedTestData",
        Gate::Types(&[
            "com.google.errorprone.CompilationTestHelper",
            "com.google.errorprone.BugCheckerRefactoringTestHelper",
        ]),
    ),
    ("RefactorSwitch", SWITCH),
    ("BadInstanceof", INSTANCEOF),
    ("EqualsBrokenForNull", Gate::Declares("equals")),
    ("RedundantNullCheck", Gate::NullChecks),
    ("ReferenceEquality", COMPARED),
    ("OptionalEquality", COMPARED),
];

fn identifier_part(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_' || character == '$'
}

pub(super) fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back().is_none_or(|character| !identifier_part(character));
        let after = text[at + word.len()..].chars().next().is_none_or(|character| !identifier_part(character));
        before && after
    })
}

/// A word is matched whole, a symbol anywhere. A unicode escape can spell any word, so a file with one holds them all.
fn has_any(text: &str, entries: &[&str]) -> bool {
    text.contains("\\u")
        || entries.iter().any(|entry| {
            if entry.starts_with(|first: char| first.is_ascii_alphabetic()) {
                has_word(text, entry)
            } else {
                text.contains(entry)
            }
        })
}

/// Whether a method or method declaration named `name` takes exactly one parameter; a receiver parameter is
/// not a parameter.
fn declares_with_one_parameter(file: &SourceFile, name: &str) -> bool {
    let mut found = false;
    walk(file.tree.root_node(), |node| {
        if found || node.kind() != "method_declaration" {
            return;
        }
        let named = node.child_by_field_name("name").is_some_and(|identifier| file.text_of(identifier) == name);
        let parameters = node.child_by_field_name("parameters").map_or(0, |list| {
            children(list).iter().filter(|parameter| matches!(parameter.kind(), "formal_parameter" | "spread_parameter")).count()
        });
        found = named && parameters == 1;
    });
    found
}

fn holds(gate: &Gate, file: &SourceFile, index: &TypeIndex) -> bool {
    let text = file.text.as_str();
    match gate {
        Gate::Declares(name) => text.contains("\\u") || declares_with_one_parameter(file, name),
        Gate::Inlined => {
            let names = index.inline_me_names();
            index.manifest_paths || (!names.is_empty() && (text.contains("\\u") || names.iter().any(|name| has_word(text, name))))
        }
        Gate::NullChecks => super::null_check_gate::holds(file, index),
        Gate::Android => index.android_compatible,
        Gate::Always => true,
        Gate::Types(names) => names.iter().any(|name| index.has(name)),
        Gate::Text(entries) => has_any(text, entries),
    }
}

/// The checks of the list that may report in the file; a check without a precondition may report anywhere.
pub fn may_report(checks: &[&str], file: &SourceFile, index: &TypeIndex) -> Vec<String> {
    checks
        .iter()
        .filter(|check| {
            PRECONDITIONS.iter().find(|(name, _)| name == *check).is_none_or(|(_, gate)| holds(gate, file, index))
        })
        .map(|check| check.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_match_whole_and_symbols_anywhere() {
        assert!(has_any("x = switch (y) {", &["switch"]));
        assert!(!has_any("int switcher = 1; mySwitch();", &["switch"]));
        assert!(!has_any("String$switch", &["switch"]));
        assert!(has_any("a != b", &["==", "!="]));
        assert!(has_any("s\\u0077itch", &["instanceof"]));
        assert!(has_any("\"\\045d\"", &["%", "\\45", "\\045"]));
        assert!(!has_any("\"\\45d\" no", &["\\045"]));
    }

    #[test]
    fn null_annotation_names_match_whole_and_the_non_null_list_wins() {
        use super::super::null_check_gate::{non_null, nullable};
        for name in ["NonNull", "RecentlyNonNull", "NonNullDecl", "RecentlyNonNullType", "NotNull", "Nonnull"] {
            assert!(non_null(name) && !nullable(name), "{name}");
        }
        for name in ["Nullable", "RecentlyNullable", "NullableDecl", "NullableType", "CheckForNull", "PolyNull", "MonotonicNonNull", "MonotonicNonNullDecl", "ProtoMethodMayReturnNull", "ProtoMethodAcceptsNullParameter", "ProtoPassThroughNullness"] {
            assert!(nullable(name) && !non_null(name), "{name}");
        }
        for name in ["NonNullable", "NotNullable", "Recently", "NonNullDeclType", "RecentlyNotNull", "nonnull", "Nullables", "NonNullFields"] {
            assert!(!non_null(name) && !nullable(name), "{name}");
        }
    }

    fn names(json: &serde_json::Value, key: &str) -> Vec<String> {
        json[key].as_array().expect("list").iter().map(|name| name.as_str().expect("name").to_string()).collect()
    }

    /// Every check a Java run enables and the engine does not run has a precondition, and each precondition is for
    /// an enabled check.
    #[test]
    fn every_check_left_to_error_prone_has_a_precondition() {
        let checks: serde_json::Value =
            serde_json::from_str(include_str!("../../../../languages/java/gradle/errorprone/checks.json"))
                .expect("json");
        let ported: Vec<String> =
            serde_json::from_str(include_str!("../../../../languages/java/gradle/errorprone/engine-checks.json"))
                .expect("json");
        let off: Vec<String> = [names(&checks, "defaultOff"), names(&checks, "disable")].concat();
        let enabled: Vec<String> =
            names(&checks, "reviewedChecks").into_iter().filter(|name| !off.contains(name)).collect();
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
