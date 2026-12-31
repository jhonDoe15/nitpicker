use super::quick::Quick;
use super::{Globs, Matcher, Options, make_re};

fn source(glob: &str, dot: bool) -> String {
    make_re(glob, Options::new(dot, false)).expect("source")
}

fn matches(glob: &str, path: &str, dot: bool) -> bool {
    Matcher::new(glob, Options::new(dot, false))
        .expect("glob")
        .is_match(path)
        .expect("answer")
}

#[test]
fn sources_are_picomatch_strings() {
    assert_eq!(
        source("foo/**", false),
        "^(?:foo(?:\\/(?!\\.)(?:(?:(?!(?:^|\\/)\\.).)*?)|$))$"
    );
    assert_eq!(source("*.js", false), "^(?:(?!\\.)(?=.)[^/]*?\\.js\\/?)$");
    assert_eq!(
        source("**/foo.js", false),
        "^(?:(?:^|\\/|(?:(?:(?!(?:^|\\/)\\.).)*?)\\/)foo\\.js)$"
    );
}

#[test]
fn dot_option_decides_hidden_segments() {
    assert!(matches("foo/**", "foo", false));
    assert!(!matches("*.js", ".a.js", false));
    assert!(!matches("**/foo.js", ".x/foo.js", false));
    assert!(matches("**/foo.js", ".x/foo.js", true));
    assert!(matches("**/.next", "a/.next", false));
    assert!(matches("**/.git/!(hooks)", ".git/x", true));
    assert!(!matches("**/.git/!(hooks)", ".git/hooks", true));
}

#[test]
fn posix_option_negates_classes() {
    let posix = Matcher::new("[!a]b", Options::new(false, true)).expect("glob");
    assert_eq!(posix.is_match("cb"), Some(true));
    assert_eq!(posix.is_match("ab"), Some(false));
    assert!(matches("[!a]b", "!b", false));
}

// `Quick` stands in for the JavaScript matcher, so both have to give the same answer for what picomatch builds.
#[test]
fn the_quick_expression_answers_as_the_javascript_one() {
    let globs = [
        "*",
        "**",
        "**/*",
        ".*",
        "*.*",
        "*.js",
        "src/**",
        "src/**/*.{ts,tsx}",
        "**/node_modules",
        ".git/!(hooks)",
        "**/dist/**",
        "a/*/b",
        "a/**/b",
        "?.ts",
        "src/!(a|b).ts",
        "@(a|b)/*",
        "+(a)/x",
        "*(a)b",
        "!src/**",
        "a.b/c-d",
        "**/.next",
        "/abs/**",
        "./src/*",
        "{a,b}/**/*.d.ts",
        "src/*.test.*",
        "**/*.{test,spec}.?(c|m)[jt]s?(x)",
        "[a-c]*",
        "src/[!a].ts",
        "*.[cm]ts",
        "[._]a",
        "!**/.next",
        "!**/*.ts",
        "!a/*/b/**",
        "**/{a,b}/**/*.ts",
    ];
    let longest = format!("{}a.ts", "x/a".repeat(41));
    let wider = format!("src/{}y.ts", "x/a".repeat(45));
    let widest = format!("{}a/.c/b.test.ts", "node_modules/".repeat(18));
    let edges = [63, 64, 127, 128, 191, 192, 255].map(|length| format!("{}/a.ts", "s".repeat(length - 5)));
    let paths = [
        "a",
        "b",
        "a.ts",
        ".a",
        ".git/hooks",
        ".git/x",
        "src",
        "src/a.ts",
        "src/b.tsx",
        "src/c.ts",
        "src/x/y.ts",
        "src/.h/y.ts",
        "node_modules",
        "x/node_modules",
        "a/b",
        "a/c/b",
        "a/c/d/b",
        "a/.c/b",
        "aa/x",
        "aab",
        "a.b/c-d",
        "x/.next",
        "/abs/q",
        "a/q.d.ts",
        "src/a.test.ts",
        "x/a.spec.mjsx",
        "a.mts",
        "_a",
        "[._]a",
        "dist/x",
        "x/dist/y/z",
        "..",
        "src/",
        "a//b",
        "a/c/b/d.ts",
        "x/.next/y",
        longest.as_str(),
        wider.as_str(),
        widest.as_str(),
    ];
    let mut quick = 0;
    for dot in [false, true] {
        for glob in globs {
            let source = make_re(glob, Options::new(dot, true)).expect("source");
            let Some(expression) = Quick::new(&source) else {
                continue;
            };
            quick += 1;
            let slow = crate::typescript::js_regex::JsRegex::new(&source, "").expect("source");
            for path in paths.into_iter().chain(edges.iter().map(String::as_str)) {
                let units: Vec<u16> = path.encode_utf16().collect();
                assert_eq!(
                    expression.is_match(path),
                    slow.test(&units),
                    "{glob} on {path}: {source}"
                );
            }
        }
    }
    assert!(quick >= 40, "only {quick} globs are quick");
}

#[test]
fn an_expression_with_other_pieces_stays_with_the_javascript_matcher() {
    for source in [
        "^(?:[a-_])$",
        "^[z-a]$",
        "^[]$",
        "^[[:alpha:]]$",
        "^(?<name>a)$",
        "^(?<!a)b$",
        "^\\w$",
        "^a{2}$",
        "^\u{e9}$",
        "a$",
        "^a|b$",
        "^(?:a",
        "^a)$",
    ] {
        assert!(Quick::new(source).is_none(), "{source}");
    }
    let any = Quick::new("^(?:.*)$").expect("an expression");
    let long = "a".repeat(300);
    for path in ["a\u{e9}", "a\rb", long.as_str()] {
        assert_eq!(any.is_match(path), None, "{path}");
    }
    assert!(matches("*", &long, false) && matches("*", "a\u{e9}", false));
}

#[test]
fn globs_indexed_by_folder_answer_as_one_by_one() {
    let globs = [
        "core/**/*.d.ts",
        "core/**",
        "core",
        "**/fixtures/**",
        "coverage/**",
        ".stryker-tmp/**",
        ".nitpicker-*",
        "evals/cases/*/fixture/**",
        "a/{b,c}/*.ts",
        "{d,e}/*.ts",
        "f/g|h/i",
        "j.k/*",
        "src/?(x)/y",
        ".a./****",
        "a.b/***",
    ];
    let paths = [
        "core",
        "core/a.d.ts",
        "core/a/b.ts",
        "cores/a.d.ts",
        "x/fixtures/a",
        "coverage",
        ".stryker-tmp/a",
        ".nitpicker-x",
        "evals/cases/one/fixture/a",
        "a/b/x.ts",
        "a/d/x.ts",
        "d/x.ts",
        "h/i",
        "f/g",
        "j.k/l",
        "jxk/l",
        "src/y",
        "src/x/y",
        ".ax/f.ts",
        "axb/c",
    ];
    let opts = Options::new(true, true);
    let matchers: Vec<Matcher> = globs.iter().map(|glob| Matcher::new(glob, opts).unwrap()).collect();
    let indexed: Globs = matchers.iter().cloned().collect();
    assert_eq!(indexed.len(), globs.len());
    for path in paths {
        let one_by_one = matchers.iter().any(|matcher| matcher.is_match(path) == Some(true));
        assert_eq!(indexed.any(path), Some(one_by_one), "{path}");
    }
}
