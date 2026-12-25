use super::{Glob, find_files};

fn matches(pattern: &str, path: &str) -> bool {
    Glob::new(pattern).expect("pattern").matches(path)
}

#[test]
fn braces_with_empty_alternatives_and_nesting() {
    assert!(matches("{,src/}app/**/page.{js,ts}", "app/page.ts"));
    assert!(matches("{,src/}app/**/page.{js,ts}", "src/app/a/b/page.js"));
    assert!(!matches("{,src/}app/**/page.{js,ts}", "lib/app/page.ts"));
    assert!(matches(
        "{,src/}app/{,[(]*[)]/}{manifest,robots}.{js,ts}",
        "app/(site)/robots.ts"
    ));
    assert!(matches(".size-limit.{json,ts,js}", ".size-limit.json"));
}

#[test]
fn stars_stay_in_their_segment() {
    assert!(matches(".github/workflows/*.{yml,yaml}", ".github/workflows/ci.yml"));
    assert!(!matches(
        ".github/workflows/*.{yml,yaml}",
        ".github/workflows/sub/ci.yml"
    ));
    assert!(matches(".github/**/action.{yml,yaml}", ".github/action.yml"));
    assert!(matches(
        ".github/**/action.{yml,yaml}",
        ".github/actions/setup/action.yaml"
    ));
    assert!(matches("**/test/**/*.{js,ts}", "test/a.ts"));
    assert!(matches("**/*{.,-,_}test.{cjs,mjs,js,cts,mts,ts}", "src/a.test.ts"));
}

#[test]
fn extglobs_as_picomatch_reads_them() {
    assert!(matches(
        "?(.)stryker.{conf,config}.{js,mjs,cjs,json}",
        ".stryker.conf.js"
    ));
    assert!(matches(
        "?(.)stryker.{conf,config}.{js,mjs,cjs,json}",
        "stryker.config.json"
    ));
    assert!(matches("**/?(*.)+(spec|test).?(c|m)[jt]s?(x)", "src/a.spec.tsx"));
    assert!(matches("**/?(*.)+(spec|test).?(c|m)[jt]s?(x)", "test.mjs"));
    assert!(!matches("**/?(*.)+(spec|test).?(c|m)[jt]s?(x)", "src/a.specs.ts"));
    assert!(matches("convex/**/*.@(js|ts)", "convex/a/b.ts"));
    assert!(Glob::new("!(a|b).js").is_none());
}

#[test]
fn finds_files_but_not_in_node_modules_or_git() {
    let dir = std::env::temp_dir().join(format!("knip-glob-{}", std::process::id()));
    for file in [
        "vite.config.ts",
        "node_modules/x/vite.config.ts",
        ".git/vite.config.ts",
        ".github/a/action.yml",
    ] {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, "").expect("write");
    }
    let patterns = ["vite.config.{js,ts}", "**/vite.config.ts", ".github/**/action.yml"].map(str::to_string);
    let found = find_files(&dir, &patterns).expect("patterns");
    std::fs::remove_dir_all(&dir).expect("clean");
    assert_eq!(
        found,
        vec![".github/a/action.yml".to_string(), "vite.config.ts".to_string()]
    );
}

#[test]
fn refuses_what_picomatch_reads_differently() {
    for pattern in [
        "{a}/v.js",
        "{a..c}/v.js",
        "(a|b)/v.js",
        "{*,**}/v.js",
        "+(a/)v.js",
        "[[:alpha:]].js",
        "\\d.js",
    ] {
        assert!(Glob::new(pattern).is_none(), "{pattern}");
    }
    for pattern in ["./v.js", "a/../v.js", "a//v.js", "a/", "!a.js"] {
        assert!(Glob::new(pattern).is_none(), "{pattern}");
    }
}

#[test]
fn negations_production_marks_links_and_git_hooks() {
    let dir = std::env::temp_dir().join(format!("knip-glob-links-{}", std::process::id()));
    for file in ["a.js", "sub/a.js", ".git/hooks/h.js", ".git/x.js"] {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, "").expect("write");
    }
    std::os::unix::fs::symlink(dir.join("a.js"), dir.join("link.js")).expect("link");
    let patterns = ["**/*.js", "!sub/**", "a.js!"].map(str::to_string);
    let found = find_files(&dir, &patterns).expect("patterns");
    std::fs::remove_dir_all(&dir).expect("clean");
    assert_eq!(found, vec![".git/hooks/h.js".to_string(), "a.js".to_string()]);
}
