//! Which files the project's test runner collects: its globs, read by picomatch, and its regular expressions.
use super::roots::{below_root, under_root};
use super::unique;
use crate::typescript::js_regex::{JsRegex, is_valid};
use crate::typescript::knip::picomatch::{Matcher, Options};
use crate::typescript::runner::policy::TestFiles;

const VITEST: [&str; 1] = ["**/*.{test,spec}.{ts,tsx,mts,cts,js,jsx,mjs,cjs}"];
const JEST: [&str; 2] = [
    "**/__tests__/**/*.?([mc])[jt]s?(x)",
    "**/?(*.)+(spec|test).?([mc])[jt]s?(x)",
];
const JEST_EXCLUDED: [&str; 1] = ["/node_modules/"];
const NODE: [&str; 6] = [
    "**/*.test.{cjs,mjs,js,cts,mts,ts}",
    "**/*-test.{cjs,mjs,js,cts,mts,ts}",
    "**/*_test.{cjs,mjs,js,cts,mts,ts}",
    "**/test-*.{cjs,mjs,js,cts,mts,ts}",
    "**/test.{cjs,mjs,js,cts,mts,ts}",
    "**/test/**/*.{cjs,mjs,js,cts,mts,ts}",
];
const MOCHA: [&str; 1] = ["test/*.{js,cjs,mjs}"];

/// What a runner collects when the project does not say.
pub fn defaults_of(runner: Option<&str>) -> TestFiles {
    let (include, exclude_regexes): (&[&str], &[&str]) = match runner {
        Some("jest") => (&JEST, &JEST_EXCLUDED),
        Some("node") => (&NODE, &[]),
        Some("mocha") => (&MOCHA, &[]),
        _ => (&VITEST, &[]),
    };
    let owned = |list: &[&str]| list.iter().map(ToString::to_string).collect();
    TestFiles {
        include: owned(include),
        exclude: Vec::new(),
        include_regexes: Vec::new(),
        exclude_regexes: owned(exclude_regexes),
    }
}

struct Patterns {
    globs: Vec<Matcher>,
    regexes: Vec<JsRegex>,
}

fn unreadable(pattern: &str) -> String {
    format!("the test file pattern {pattern:?} is not one the engine can read")
}

impl Patterns {
    fn new(globs: &[String], regexes: &[String]) -> Result<Patterns, String> {
        let dot = Options::new(true, false);
        let flags = |source: &str| if is_valid(source, "u") { "u" } else { "" };
        Ok(Patterns {
            globs: globs
                .iter()
                .map(|glob| Matcher::new(glob, dot).ok_or_else(|| unreadable(glob)))
                .collect::<Result<_, _>>()?,
            regexes: regexes
                .iter()
                .map(|source| JsRegex::new(source, flags(source)).ok_or_else(|| unreadable(source)))
                .collect::<Result<_, _>>()?,
        })
    }

    fn matches(&self, file: &str) -> Option<bool> {
        for glob in &self.globs {
            if glob.is_match(file)? {
                return Some(true);
            }
        }
        if self.regexes.is_empty() {
            return Some(false);
        }
        let units: Vec<u16> = format!("/{file}").encode_utf16().collect();
        for regex in &self.regexes {
            if regex.test(&units)? {
                return Some(true);
            }
        }
        Some(false)
    }
}

pub struct TestMatcher {
    included: Patterns,
    excluded: Patterns,
}

impl TestMatcher {
    pub fn new(files: &TestFiles) -> Result<TestMatcher, String> {
        Ok(TestMatcher {
            included: Patterns::new(&files.include, &files.include_regexes)?,
            excluded: Patterns::new(&files.exclude, &files.exclude_regexes)?,
        })
    }

    /// A pattern that takes too long on the path stops the command.
    pub fn is_match(&self, posix: &str) -> bool {
        let mut file = posix;
        while let Some(rest) = file.strip_prefix("./") {
            file = rest;
        }
        let verdict = match self.included.matches(file) {
            Some(true) => self.excluded.matches(file).map(|excluded| !excluded),
            other => other,
        };
        verdict.unwrap_or_else(|| crate::cli::fail(&format!("a test file pattern takes too long on {file}")))
    }
}

fn scoped(root: &str, glob: &str, below: &str) -> Vec<String> {
    let mut globs = vec![under_root(root, glob)];
    let folder = root.rsplit('/').next().unwrap_or(root);
    if let Some((segment, after)) = below.split_once('/')
        && segment == folder
    {
        globs.push(under_root(root, after));
    }
    globs
}

/// The globs that start anywhere, under each of the roots; the others as they are.
pub fn root_scoped(roots: &[String], include: &[String]) -> Vec<String> {
    unique(include.iter().flat_map(|glob| match glob.strip_prefix("**/") {
        Some(below) => roots.iter().flat_map(|root| scoped(root, glob, below)).collect(),
        None => vec![glob.clone()],
    }))
}

/// The runner's own globs under the source roots, without the names that every layout takes for a test.
pub fn under_sources(source_roots: &[String], files: &TestFiles) -> Vec<String> {
    let extra: Vec<String> = files
        .include
        .iter()
        .filter(|glob| !VITEST.contains(&glob.as_str()))
        .cloned()
        .collect();
    root_scoped(source_roots, &extra)
        .into_iter()
        .filter(|glob| source_roots.iter().any(|root| below_root(glob, root).is_some()))
        .collect()
}
