use super::{Matcher, Options, make_re};

fn source(glob: &str, dot: bool) -> String {
    make_re(glob, Options::new(dot, false)).expect("source")
}

fn matches(glob: &str, path: &str, dot: bool) -> bool {
    Matcher::new(glob, Options::new(dot, false)).expect("glob").is_match(path).expect("answer")
}

#[test]
fn sources_are_picomatch_strings() {
    assert_eq!(source("foo/**", false), "^(?:foo(?:\\/(?!\\.)(?:(?:(?!(?:^|\\/)\\.).)*?)|$))$");
    assert_eq!(source("*.js", false), "^(?:(?!\\.)(?=.)[^/]*?\\.js\\/?)$");
    assert_eq!(source("**/foo.js", false), "^(?:(?:^|\\/|(?:(?:(?!(?:^|\\/)\\.).)*?)\\/)foo\\.js)$");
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
