//! What each path of a project is: source, test, generated, fixture or excluded, resolved from the policy as
//! `preset/layout.mts` resolves it. Lists and classifiers have the names they have there.
mod classify;
pub mod excluded;
pub mod roots;
pub mod test_files;
#[cfg(test)]
mod tests;

use super::policy::{Policy, TestFiles};
use crate::project::glob::escape_js;
use classify::{Basis, Classifiers};
use excluded::{excluded, lint_ignored, pattern_of};
use roots::{normalize_root, under_root};
use std::collections::HashSet;
use std::path::Path;

pub const END_TO_END_ROOT: &str = "e2e";
const SOURCE_ROOTS: [&str; 1] = ["src"];
const TEST_ROOTS: [&str; 4] = ["test", "tests", "__tests__", END_TO_END_ROOT];
const CODE_EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];
const JAVASCRIPT_EXTENSIONS: [&str; 4] = ["js", "mjs", "cjs", "jsx"];
const TYPESCRIPT_IN_JAVASCRIPT: [&str; 3] = ["ts", "mts", "cts"];
const FORMAT_EXTENSIONS: [&str; 4] = ["ts", "tsx", "mts", "mjs"];
const SOURCE_TEST_DIRECTORIES: [&str; 2] = ["__tests__", "__mocks__"];
const TEST_SUPPORT_DIRECTORY: &str = "test-support";

pub struct Extensions {
    pub code: Vec<String>,
    pub entries: Vec<String>,
    pub formatted: Vec<String>,
}

/// The layout's globs, in the order the tools are given them.
pub struct LayoutGlobs {
    pub sources: Vec<String>,
    pub tests: Vec<String>,
    pub unit_tests: Vec<String>,
    pub runnable_tests: Vec<String>,
    pub runner_source_tests: Vec<String>,
    pub source_test_directories: Vec<String>,
    pub test_support: Vec<String>,
    pub end_to_end: Vec<String>,
    pub excluded: Vec<String>,
    pub hidden: Vec<String>,
    pub lint_ignored: Vec<String>,
    pub runtime_excluded: Vec<String>,
}

pub struct Layout {
    pub javascript: bool,
    pub colocated_tests: bool,
    pub extensions: Extensions,
    pub source_roots: Vec<String>,
    /// The first source root.
    pub source_root: String,
    pub test_roots: Vec<String>,
    pub executed_test_roots: Vec<String>,
    /// The source roots, then the test roots.
    pub graph_roots: Vec<String>,
    pub entry_points: Vec<String>,
    pub test_files: TestFiles,
    pub globs: LayoutGlobs,
    /// Sources of JavaScript regular expressions, for the tools that take them.
    pub graph_include_only: String,
    pub exclude_pattern: Option<String>,
    pub generated_file_pattern: Option<String>,
    classifiers: Classifiers,
}

/// Each value once, where it comes first.
pub fn unique(values: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut known = HashSet::new();
    values.into_iter().filter(|value| known.insert(value.clone())).collect()
}

fn owned(values: &[&str]) -> Vec<String> {
    values.iter().map(ToString::to_string).collect()
}

fn roots_of(named: Option<Vec<String>>, default: &[&str]) -> Vec<String> {
    named
        .unwrap_or_else(|| owned(default))
        .iter()
        .map(|root| normalize_root(root))
        .collect()
}

fn extensions_of(javascript: bool) -> Extensions {
    if !javascript {
        return Extensions {
            code: owned(&CODE_EXTENSIONS),
            entries: owned(&["ts"]),
            formatted: owned(&FORMAT_EXTENSIONS),
        };
    }
    let code = owned(&[&TYPESCRIPT_IN_JAVASCRIPT[..], &JAVASCRIPT_EXTENSIONS].concat());
    Extensions {
        entries: owned(&[&JAVASCRIPT_EXTENSIONS[..], &TYPESCRIPT_IN_JAVASCRIPT].concat()),
        formatted: code.clone(),
        code,
    }
}

fn under_each(roots: &[String], rests: &[String]) -> Vec<String> {
    roots
        .iter()
        .flat_map(|root| rests.iter().map(|rest| under_root(root, rest)))
        .collect()
}

fn include_only(roots: &[String]) -> String {
    if roots.iter().any(|root| roots::is_project_root(root)) {
        return "^".to_string();
    }
    let escaped: Vec<String> = roots.iter().map(|root| escape_js(root)).collect();
    format!("^({})(?:/|$)", escaped.join("|"))
}

fn exactly(files: &[String]) -> Option<String> {
    let escaped: Vec<String> = files.iter().map(|file| escape_js(file)).collect();
    (!files.is_empty()).then(|| format!("^(?:{})$", escaped.join("|")))
}

impl Layout {
    /// The layout of the project in the folder `root`.
    pub fn resolve(policy: &Policy, root: &Path) -> Result<Layout, String> {
        let options = policy.layout();
        let javascript = policy.is_javascript();
        let colocated_tests = options.colocated_tests == true;
        let extensions = extensions_of(javascript);
        let source_roots = roots_of(options.source_roots.clone(), &SOURCE_ROOTS);
        let test_roots = roots_of(options.test_roots.clone(), &TEST_ROOTS);
        let graph_roots = [source_roots.clone(), test_roots.clone()].concat();
        let test_files = policy.test_files();
        let left_out = excluded(&options, policy.exclude());
        let extension = format!("{{{}}}", extensions.code.join(","));
        let unit_extension = if javascript { extension.as_str() } else { "ts" };
        let runner_source_tests = test_files::under_sources(&source_roots, &test_files);
        let has_end_to_end = test_roots.iter().any(|root| root == END_TO_END_ROOT);
        let globs = LayoutGlobs {
            sources: under_each(&source_roots, &[format!("**/*.{extension}")]),
            tests: [
                under_each(&test_roots, &[format!("**/*.{extension}")]),
                under_each(
                    &source_roots,
                    &[
                        format!("**/*.{{test,spec}}.{extension}"),
                        format!("**/*.e2e-spec.{extension}"),
                    ],
                ),
                runner_source_tests.clone(),
            ]
            .concat(),
            unit_tests: [
                under_each(&source_roots, &[format!("**/__tests__/**/*.{unit_extension}")]),
                under_each(&test_roots, &[format!("unit/**/*.{unit_extension}")]),
            ]
            .concat(),
            runnable_tests: test_files::root_scoped(&graph_roots, &test_files.include),
            runner_source_tests,
            source_test_directories: under_each(
                &source_roots,
                &SOURCE_TEST_DIRECTORIES.map(|folder| format!("**/{folder}/**")),
            ),
            test_support: if colocated_tests {
                under_each(&source_roots, &[format!("**/{TEST_SUPPORT_DIRECTORY}/**")])
            } else {
                Vec::new()
            },
            end_to_end: if has_end_to_end {
                vec![format!("{END_TO_END_ROOT}/**/*.{extension}")]
            } else {
                Vec::new()
            },
            lint_ignored: lint_ignored(&left_out.excluded_globs, policy.generated_files()),
            runtime_excluded: [left_out.excluded_globs.clone(), owned(&["**/*.d.ts"])].concat(),
            excluded: left_out.excluded_globs,
            hidden: left_out.hidden_globs,
        };
        let executed_test_roots = test_roots
            .iter()
            .filter(|root| options.test_roots.is_some() || *root != END_TO_END_ROOT)
            .cloned()
            .collect();
        let classifiers = Classifiers::new(&Basis {
            root,
            source_roots: &source_roots,
            test_roots: &test_roots,
            extensions: &extensions.code,
            colocated_tests,
            hidden_globs: &globs.hidden,
            generated_files: policy.generated_files(),
            test_files: &test_files,
        })?;
        Ok(Layout {
            classifiers,
            javascript,
            colocated_tests,
            source_root: source_roots.first().map_or("src", String::as_str).to_string(),
            executed_test_roots,
            entry_points: policy.entry_points(),
            graph_include_only: include_only(&graph_roots),
            exclude_pattern: pattern_of(&globs.hidden),
            generated_file_pattern: exactly(policy.generated_files()),
            extensions,
            source_roots,
            test_roots,
            graph_roots,
            test_files,
            globs,
        })
    }
}
