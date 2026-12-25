use super::relative_tests::{answer, fixture, resolver};
use super::*;
use std::fs;

fn mapping(root: &Path, entries: &[(&str, &[&str])]) -> Vec<Mapping> {
    entries
        .iter()
        .map(|(pattern, paths)| Mapping {
            pattern: pattern.to_string(),
            paths: paths
                .iter()
                .map(|path| format!("{}/{path}", root.to_str().unwrap()))
                .collect(),
        })
        .collect()
}

#[test]
fn splits_module_names_like_enhanced_resolve() {
    assert_eq!(modules_split("foo"), ("foo", None));
    assert_eq!(modules_split("foo/bar/baz"), ("foo", Some("/bar/baz")));
    assert_eq!(modules_split("@s/p"), ("@s/p", None));
    assert_eq!(modules_split("@s/p/x"), ("@s/p", Some("/x")));
    assert_eq!(modules_split("@s"), ("@s", None));
}

fn modules_split(name: &str) -> (&str, Option<&str>) {
    super::modules::split_for_tests(name)
}

#[test]
fn looks_up_node_modules_and_types_in_every_folder_above() {
    let root = fixture(
        "modules",
        &[
            ("node_modules/a/package.json", r#"{"main":"dist/a.js"}"#),
            ("node_modules/a/dist/a.js", ""),
            ("node_modules/a/sub.ts", ""),
            ("node_modules/@s/p/index.js", ""),
            ("node_modules/@types/t/index.d.ts", ""),
            ("node_modules/@types/t/index.ts", ""),
            ("node_modules/file.js", ""),
            ("app/node_modules/a/index.js", ""),
            ("app/src/x.ts", ""),
        ],
    );
    let resolver = resolver(Some(Vec::new()));
    let found = |dir: &str, name: &str| answer(&resolver, &root, dir, name);
    assert_eq!(
        found("app/src", "a").as_deref(),
        Some("/app/node_modules/a/index.js"),
        "closest folder first"
    );
    assert_eq!(found("src", "a").as_deref(), Some("/node_modules/a/dist/a.js"));
    let next = found("app/src", "a/sub");
    assert_eq!(
        next.as_deref(),
        Some("/node_modules/a/sub.ts"),
        "a miss moves on to the next folder"
    );
    assert_eq!(found("src", "a/sub").as_deref(), Some("/node_modules/a/sub.ts"));
    assert_eq!(found("src", "@s/p").as_deref(), Some("/node_modules/@s/p/index.js"));
    assert_eq!(found("src", "t").as_deref(), Some("/node_modules/@types/t/index.ts"));
    assert_eq!(
        found("src", "file").as_deref(),
        Some("/node_modules/file.js"),
        "single file module"
    );
    assert_eq!(found("src", "nothing"), None);
    assert_eq!(
        resolver.answer(&root.join("src"), "nothing"),
        Answer::Missing,
        "nothing found is an answer too"
    );
    assert_eq!(resolver.answer(&root.join("src"), "virtual:x"), Answer::Unknown);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn applies_the_tsconfig_mapping_before_node_modules() {
    let root = fixture(
        "mapping",
        &[
            ("src/lib/one.ts", ""),
            ("src/lib/two/index.tsx", ""),
            ("src/pkg/package.json", r#"{"main":"main.js"}"#),
            ("src/pkg/main.js", ""),
            ("src/react.ts", ""),
            ("node_modules/react/index.js", ""),
            ("node_modules/@lib/zero/index.js", ""),
        ],
    );
    let base = root.to_str().unwrap();
    let entries = mapping(&root, &[("@lib/*", &["src/lib/*"]), ("*", &["src/*"])]);
    let resolver = resolver(Some(entries));
    let found = |name: &str| answer(&resolver, &root, "src", name);
    assert_eq!(found("@lib/one").as_deref(), Some("/src/lib/one.ts"));
    assert_eq!(found("@lib/two").as_deref(), Some("/src/lib/two/index.tsx"));
    assert_eq!(found("pkg").as_deref(), Some("/src/pkg/main.js"));
    assert_eq!(
        found("react").as_deref(),
        Some("/src/react.ts"),
        "the mapping wins over node_modules"
    );
    assert_eq!(
        found("@lib/zero").as_deref(),
        Some("/node_modules/@lib/zero/index.js"),
        "no candidate falls through"
    );
    assert!(base.starts_with('/'));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn matches_stars_like_tsconfig_paths() {
    assert_eq!(
        super::modules::match_star_for_tests("@/*", "@/a/b"),
        Some("a/b".to_string())
    );
    assert_eq!(
        super::modules::match_star_for_tests("a*b", "axxb"),
        Some("xxb".to_string()),
        "keeps the suffix"
    );
    assert_eq!(super::modules::match_star_for_tests("a*", "b"), None);
    assert_eq!(
        super::modules::match_star_for_tests("abc", "abc"),
        None,
        "exact keys are matched by the caller"
    );
    assert_eq!(
        super::modules::match_star_for_tests("x*é", "xabé"),
        Some("abé".to_string()),
        "cuts where JavaScript does"
    );
    assert_eq!(
        super::modules::match_star_for_tests("x*yz", "xabyz"),
        Some("aby".to_string()),
        "a plain ASCII suffix is cut as before"
    );
    assert_eq!(super::modules::match_star_for_tests("é*", "éa"), Some("a".to_string()));
}
