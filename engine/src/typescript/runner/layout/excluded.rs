//! What a project leaves out of its checks: the globs of the policy with those nitpicker adds, and the one regular
//! expression that tools written in JavaScript read them as.
use super::roots::{is_project_root, normalize_root};
use super::unique;
use crate::project::glob::{escape_js, js_source};
use crate::typescript::runner::policy::LayoutOptions;

pub const OUTPUT_FOLDERS: [&str; 6] = ["dist", "build", "generated", "coverage", "reports/quality", "target"];
const NODE_MODULES: &str = "**/node_modules/**";
const PROJECT_ROOT_FILES: [&str; 11] = [
    "**/.*/**",
    "*.config.{js,cjs,mjs,ts,cts,mts}",
    "*.conf.{js,cjs}",
    ".*rc.{js,cjs,mjs,ts,json}",
    "Gruntfile.{js,cjs,mjs,ts}",
    "Gulpfile.{js,cjs,mjs,ts}",
    "gruntfile.{js,cjs,mjs,ts}",
    "gulpfile.{js,cjs,mjs,ts}",
    "babel.config.*",
    "jest.setup.*",
    "vitest.setup.*",
];
const PROJECT_ROOT_FOLDERS: [&str; 12] = [
    "out",
    "public",
    "storybook-static",
    "tmp",
    "temp",
    ".git",
    "examples",
    "example",
    "bench",
    "benchmark",
    "benchmarks",
    "docs",
];
const FIXTURE_GLOBS: [&str; 8] = [
    "**/fixtures/**/*",
    "**/__fixtures__/**/*",
    "**/__testfixtures__/**/*",
    "**/test-cases/**/*",
    "**/testdata/**/*",
    "**/*.{actual,expected}.*",
    "**/*.test/{actual,expected}.*",
    "**/*.{bundle,min}.{js,cjs,mjs}",
];

pub struct Excluded {
    pub excluded_globs: Vec<String>,
    /// Without the globs that every project has, which name folders no listing holds.
    pub hidden_globs: Vec<String>,
}

fn folders(names: &[&str]) -> impl Iterator<Item = String> {
    names.iter().map(|folder| format!("{folder}/**"))
}

fn built_in() -> Vec<String> {
    folders(&OUTPUT_FOLDERS).chain([NODE_MODULES.to_string()]).collect()
}

fn root_globs(options: &LayoutOptions) -> Vec<String> {
    let whole_project = options
        .source_roots
        .iter()
        .flatten()
        .any(|root| is_project_root(&normalize_root(root)));
    if !whole_project {
        return Vec::new();
    }
    unique(
        built_in()
            .into_iter()
            .chain(PROJECT_ROOT_FILES.map(String::from))
            .chain(folders(&PROJECT_ROOT_FOLDERS)),
    )
}

pub fn excluded(options: &LayoutOptions, exclude: &[String]) -> Excluded {
    let built_in = built_in();
    let root_globs = root_globs(options);
    let own = options.excluded_globs.clone();
    let hidden_globs = own
        .iter()
        .flatten()
        .filter(|glob| !built_in.contains(glob))
        .chain(&root_globs)
        .chain(exclude)
        .cloned()
        .collect();
    let mut excluded_globs = unique(own.unwrap_or(built_in).into_iter().chain(root_globs));
    excluded_globs.extend_from_slice(exclude);
    Excluded {
        excluded_globs,
        hidden_globs,
    }
}

/// The path as a glob of ESLint's dialect that matches it alone.
pub fn literal_glob(file: &str) -> String {
    file.chars().fold(String::new(), |mut glob, character| {
        if r"\*?[]{}()!+@#".contains(character) {
            glob.push('\\');
        }
        glob.push(character);
        glob
    })
}

pub fn lint_ignored(excluded_globs: &[String], generated_files: &[String]) -> Vec<String> {
    unique(
        excluded_globs
            .iter()
            .cloned()
            .chain(FIXTURE_GLOBS.map(String::from))
            .chain(generated_files.iter().map(|file| literal_glob(file))),
    )
}

/// The common shapes of a glob, each with the regular expression that takes many of that shape at once.
const SHAPES: usize = 5;

fn shape_of(glob: &str) -> Option<(usize, String)> {
    let plain = |part: &&str| !part.is_empty() && !part.contains(['*', '?', '{', '}', '[', ']', '\\']);
    let segment = |part: &&str| plain(part) && !part.contains('/');
    let anywhere = glob.strip_prefix("**/");
    let parts = [
        glob.strip_suffix("/**").filter(plain),
        anywhere.and_then(|rest| rest.strip_suffix("/**")).filter(segment),
        anywhere.and_then(|rest| rest.strip_prefix('*')).filter(segment),
        glob.strip_prefix('*').filter(segment),
        anywhere.filter(segment),
    ];
    parts
        .into_iter()
        .enumerate()
        .find_map(|(shape, part)| part.map(|part| (shape, escape_js(part))))
}

fn folded(shape: usize, alternatives: &str) -> String {
    match shape {
        0 => format!("^(?:{alternatives})/"),
        1 => format!("(?:^|/)(?:{alternatives})/"),
        2 => format!("(?:^|/)[^/]*(?:{alternatives})$"),
        3 => format!("^[^/]*(?:{alternatives})$"),
        _ => format!("(?:^|/)(?:{alternatives})$"),
    }
}

/// The globs as the source of one JavaScript regular expression.
pub fn pattern_of(globs: &[String]) -> Option<String> {
    let mut grouped: [Vec<String>; SHAPES] = Default::default();
    let mut others = Vec::new();
    for glob in globs {
        match shape_of(glob) {
            Some((shape, part)) => grouped[shape].push(part),
            None => others.push(js_source(glob)),
        }
    }
    let parts: Vec<String> = grouped
        .iter()
        .enumerate()
        .filter(|(_, alternatives)| !alternatives.is_empty())
        .map(|(shape, alternatives)| folded(shape, &alternatives.join("|")))
        .chain(others)
        .collect();
    (!parts.is_empty()).then(|| parts.join("|"))
}
