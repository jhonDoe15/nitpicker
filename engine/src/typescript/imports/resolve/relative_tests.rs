use super::*;
use std::fs;

pub(super) fn fixture(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("nitpicker-resolve-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    root
}

pub(super) fn resolver(mapping: Option<Vec<Mapping>>) -> Resolver {
    Resolver::new(
        [".ts", ".tsx", ".js"].iter().map(ToString::to_string).collect(),
        mapping,
    )
}

pub(super) fn answer(resolver: &Resolver, root: &Path, dir: &str, specifier: &str) -> Option<String> {
    let prefix = root.to_str().unwrap();
    resolver
        .resolve(&root.join(dir), specifier)
        .map(|found| found.strip_prefix(prefix).unwrap().to_string())
}

#[test]
fn resolves_relative_names_in_enhanced_resolve_order() {
    let root = fixture(
        "order",
        &[
            ("src/b.js", ""),
            ("src/b.tsx", ""),
            ("src/h", ""),
            ("src/h.ts", ""),
            ("src/i.ts", ""),
            ("src/i/index.ts", ""),
            ("src/c/index.tsx", ""),
            ("src/j/index", ""),
            ("src/j/index.ts", ""),
            ("up/g.ts", ""),
        ],
    );
    let resolver = resolver(None);
    let found = |dir: &str, name: &str| answer(&resolver, &root, dir, name);
    assert_eq!(
        found("src", "./b").as_deref(),
        Some("/src/b.tsx"),
        "extension list order"
    );
    assert_eq!(
        found("src", "./h").as_deref(),
        Some("/src/h"),
        "raw file before extension"
    );
    assert_eq!(
        found("src", "./i").as_deref(),
        Some("/src/i.ts"),
        "file before directory index"
    );
    assert_eq!(found("src", "./c").as_deref(), Some("/src/c/index.tsx"));
    assert_eq!(
        found("src", "./j").as_deref(),
        Some("/src/j/index"),
        "index without extension first"
    );
    assert_eq!(found("src/sub", "../../up/g").as_deref(), Some("/up/g.ts"));
    assert_eq!(found("src", "./missing"), None);
    assert_eq!(found("src", "./b/"), None);
    assert_eq!(found("src", "b"), None, "bare names need a mapping");
    assert_eq!(found("src", "./b?raw"), None);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn follows_the_main_field_of_a_folder() {
    let root = fixture(
        "main",
        &[
            ("src/d/package.json", r#"{"main":"lib"}"#),
            ("src/d/lib.js", ""),
            ("src/e/package.json", r#"{"main":"./gone.js"}"#),
            ("src/e/index.ts", ""),
            ("src/f/package.json", r#"{"main":"./inner"}"#),
            ("src/f/inner/package.json", r#"{"main":"./start.ts"}"#),
            ("src/f/inner/start.ts", ""),
            ("src/g/package.json", r#"{"main":"."}"#),
            ("src/g/index.js", ""),
            ("src/broken/package.json", "{"),
            ("src/broken/index.ts", ""),
            ("src/null/package.json", "null"),
            ("src/null/index.ts", ""),
            ("src/self/package.json", r#"{"main":"j/.."}"#),
            ("src/self/index.ts", ""),
            ("src/self/j/x", ""),
            ("src/query/package.json", r#"{"main":"lib?x.js"}"#),
            ("src/query/lib?x.js", ""),
        ],
    );
    let resolver = resolver(None);
    let found = |name: &str| answer(&resolver, &root, "src", name);
    assert_eq!(
        found("./d").as_deref(),
        Some("/src/d/lib.js"),
        "main without ./ is relative"
    );
    assert_eq!(
        found("./e").as_deref(),
        Some("/src/e/index.ts"),
        "missing main falls back to index"
    );
    assert_eq!(
        found("./f").as_deref(),
        Some("/src/f/inner/start.ts"),
        "main into a folder with its own main"
    );
    assert_eq!(found("./g").as_deref(), Some("/src/g/index.js"));
    assert_eq!(
        found("./broken"),
        None,
        "a package.json that does not parse is left to enhanced-resolve"
    );
    assert_eq!(
        found("./null"),
        None,
        "a package.json that is not an object or array is left to enhanced-resolve"
    );
    assert_eq!(
        found("./self"),
        None,
        "a main that folds to its own folder is left to enhanced-resolve"
    );
    assert_eq!(
        found("./query"),
        None,
        "a main with a query is left to enhanced-resolve"
    );
    let _ = fs::remove_dir_all(&root);
}
