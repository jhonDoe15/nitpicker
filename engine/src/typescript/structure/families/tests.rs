use super::groups::Groups;
use super::key_tables::key_tables;
use super::words::{Texts, member_keys, name_words, path_words};
use super::{Found, findings};
use crate::project::facts::{Definition, Source};

fn part(name: &str, kind: &'static str, tokens: &[&str]) -> Definition {
    Definition {
        name: name.to_string(),
        kind: kind.into(),
        line: 1,
        tokens: tokens.iter().map(ToString::to_string).collect(),
        ..Definition::default()
    }
}

fn module(path: &str, parts: Vec<Definition>) -> Source {
    let numbered = parts
        .into_iter()
        .zip(1..)
        .map(|(part, line)| Definition { line, ..part });
    Source {
        path: path.to_string(),
        definitions: numbered.collect(),
        ..Source::default()
    }
}

#[test]
fn names_are_read_as_words() {
    let read = |name| name_words(name).join(" ");
    assert_eq!(read("readUserName"), "read user name");
    assert_eq!(read("HTTPServer"), "http server");
    assert_eq!(read("parseURL2_v10"), "parse url 2 v 10");
    assert_eq!(read("aB"), "a b");
    assert_eq!(read("MAX_SIZE"), "max size");
    assert_eq!(read("größe"), "gr e");
    assert_eq!(read("_$"), "");
}

#[test]
fn a_member_is_known_with_and_without_a_word_of_its_path() {
    let path = path_words("src/go/go-analyzer.test.ts");
    assert_eq!(path, ["src", "go", "analyzer", "test"]);
    assert_eq!(
        member_keys("goAnalyzerFiles", &path),
        ["go-analyzer-files", "analyzer-files", "go-files"]
    );
    assert_eq!(member_keys("go", &path), ["go"]);
}

#[test]
fn a_token_loses_the_words_of_its_own_path() {
    let mut texts = Texts::default();
    let user = texts.text("user");
    for (token, expected) in [
        ("readUserName", "read-name"),
        ("user", "$"),
        ("2:user list", "string:list"),
        ("2:Other list", "2:Other list"),
        ("OtherList", "other-list"),
        ("=>", "=>"),
    ] {
        let token = texts.token(token);
        assert_eq!(texts.neutral(token, &[user]), texts.text(expected), "{expected}");
    }
}

/// Four parts, two of them code, that only differ in the word of the folder.
fn analyzer(word: &str) -> Vec<Definition> {
    let named = |name: &str| format!("{word}{name}");
    let code: Vec<String> = (0..24).map(|token| format!("{word}Token{}", token % 9)).collect();
    let code: Vec<&str> = code.iter().map(String::as_str).collect();
    let mut reversed = code.clone();
    if word == "go" {
        reversed.reverse();
    }
    vec![
        part(&named("Settings"), "type", &["{", word, "}"]),
        part("LIMIT", "const", &["40"]),
        part(&named("Files"), "function", &code),
        part(&named("Run"), "class", &reversed),
    ]
}

fn paths(found: &[Found]) -> Vec<&str> {
    found.iter().map(|found| found.path.as_str()).collect()
}

fn three() -> Vec<Source> {
    ["rust", "go", "python"]
        .map(|word| module(&format!("src/{word}/{word}.ts"), analyzer(word)))
        .into()
}

#[test]
fn modules_that_repeat_renamed_and_reordered_parts_are_a_family() {
    let found = findings(&three());
    assert_eq!(
        paths(&found),
        ["src/go/go.ts", "src/python/python.ts", "src/rust/rust.ts"]
    );
    assert_eq!(
        found[0],
        Found {
            rule: "parallel-modules",
            path: "src/go/go.ts".to_string(),
            identity: "parallel-modules:b2cad83093a2215664b68df4".to_string(),
            symbol: None,
            line: 1,
            message: "This module repeats 4 parts of src/python/python.ts, src/rust/rust.ts (`goSettings`, `LIMIT`, \
                      `goFiles` and 1 more), with renamed names or reordered statements. Move the shared parts into \
                      one module that takes the parts that differ as parameters."
                .to_string(),
        }
    );
}

#[test]
fn a_family_needs_three_folders_four_parts_and_two_of_code() {
    let mut one_folder = three();
    one_folder[0].path = "src/go/rust.ts".to_string();
    assert_eq!(findings(&one_folder), []);
    let without = |index: usize| {
        let mut modules = three();
        modules[1].definitions.remove(index);
        findings(&modules)
    };
    assert_eq!((without(1), without(3)), (vec![], vec![]));
    let mut entries = three();
    entries[1].definitions[2].entry = true;
    assert_eq!(findings(&entries), []);
}

#[test]
fn code_that_shares_too_few_tokens_is_not_the_same_part() {
    let mut modules = three();
    for token in &mut modules[1].definitions[2].tokens[..9] {
        *token = "other".to_string();
    }
    assert_eq!(findings(&modules), []);
}

#[test]
fn a_module_is_reported_for_its_largest_family() {
    let mut modules = three();
    modules.push(module("src/java/java.ts", analyzer("java")));
    for wide in &mut modules[..3] {
        wide.definitions.push(part("extra", "enum", &["one"]));
    }
    let found = findings(&modules);
    assert_eq!(found.len(), 4);
    assert!(found.iter().all(|found| found.message.contains("repeats 4 parts of ")));
}

const BODY: [&str; 9] = ["{", "a", ":", "1", ",", "b", ":", "2", "}"];

fn tables(tokens: &[&str]) -> Vec<(String, String, bool, bool)> {
    let part = part("TABLE", "const", tokens);
    let read = key_tables("src/a.ts", &part).into_iter();
    read.map(|table| (table.name, table.keys.join(" "), table.checked, table.uniform))
        .collect()
}

fn expected(name: &str, keys: &str, checked: bool, uniform: bool) -> (String, String, bool, bool) {
    (name.to_string(), keys.to_string(), checked, uniform)
}

#[test]
fn an_object_literal_and_those_inside_it_are_tables() {
    let nested = [
        &["=", "{", "in", ":"][..],
        &BODY,
        &[",", "2:x-y", ":", "[", "1", "]", "}"],
    ]
    .concat();
    assert_eq!(
        tables(&nested),
        [
            expected("TABLE", "in x-y", false, false),
            expected("TABLE.in", "a b", false, true)
        ]
    );
    assert_eq!(
        tables(&["=", "{", "a", ":", "}"]),
        [expected("TABLE", "a", false, true)]
    );
    assert_eq!(
        tables(&[&[")", "="][..], &BODY].concat()),
        [expected("TABLE", "a b", false, true)]
    );
    assert_eq!(tables(&["=", "{", "...", "a", "}"]), []);
    assert_eq!(tables(&["=", "f", "(", "{", "a", ":", "1", "}", ")"]), []);
}

#[test]
fn a_name_that_javascript_objects_inherit_is_a_key_like_any_other() {
    let inherited = ["=", "{", "constructor", ":", "1", ",", "toString", ":", "2", "}"];
    assert_eq!(
        tables(&inherited),
        [expected("TABLE", "constructor toString", false, true)]
    );
}

#[test]
fn a_type_with_narrow_keys_checks_the_table() {
    let typed = |before: &[&str], after: &[&str]| tables(&[before, &["="], &BODY, after].concat())[0].2;
    assert!(typed(&["Record", "<", "Kind", ",", "number", ">"], &[]));
    assert!(typed(&["Record", "<", "string", ">"], &[]));
    assert!(typed(&["{", "[", "K", "in", "Kind", "]", ":", "X", "}"], &[]));
    assert!(typed(&[], &["satisfies", "Record", "<", "Kind", ",", "X", ">"]));
    assert!(!typed(&["Record", "<", "string", "|", "number", ",", "X", ">"], &[]));
    assert!(!typed(
        &["Partial", "<", "Record", "<", "Kind", ",", "X", ">", ">"],
        &[]
    ));
}

#[test]
fn a_group_that_is_never_closed_ends_with_the_group_around_it() {
    let tokens = ["(", "a", "{", "b", ")"].map(str::to_string);
    let groups = Groups::of(&tokens);
    let outer = groups.opened(groups.whole().items.first(), "(").expect("a group");
    let inner = groups.opened(outer.items.get(1), "{").expect("a group");
    assert_eq!((outer.end, inner.end), (5, 4));
}

fn keyed(path: &str, keys: &[&str]) -> Source {
    let mut tokens = vec!["=", "{"];
    for key in keys {
        tokens.extend([key, ":", "1", ","]);
    }
    tokens.push("}");
    module(path, vec![part("TABLE", "const", &tokens)])
}

#[test]
fn a_table_without_a_key_of_four_other_modules_is_reported() {
    let mut modules: Vec<Source> = ["a", "b", "c", "d"]
        .map(|name| keyed(&format!("src/{name}.ts"), &["go", "java", "rust", "python"]))
        .into();
    modules.push(keyed("src/late.ts", &["go", "java", "rust"]));
    assert_eq!(
        findings(&modules),
        [Found {
            rule: "repeated-key-table",
            path: "src/late.ts".to_string(),
            identity: "repeated-key-table:TABLE:python".to_string(),
            symbol: Some("TABLE".to_string()),
            line: 1,
            message: "`TABLE` is keyed by the same names as tables in 4 other modules (src/a.ts, src/b.ts, src/c.ts \
                      and 1 more), but has no `python`. Derive the tables from one registry of these names, so that a \
                      new name cannot be missed in one of them."
                .to_string(),
        }]
    );
    modules.remove(0);
    assert_eq!(findings(&modules), []);
}
