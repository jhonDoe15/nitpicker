//! Whether an import of a test names production code by its text alone. Most tests import the code they test by a
//! relative path, so this settles nearly every file without a question to the caller, who resolves the rest: aliases,
//! packages, and helpers that import production code in their turn.
use crate::typescript::lint_facts::{Project, lexical, project_at};
use crate::typescript::rules::Context;
use crate::typescript::runner::layout::Layout;
use crate::typescript::runner::layout::roots::to_posix;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static SUPPORT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|/)(?:__tests__|fixtures)(?:/|$)|\.(?:test|spec)\.[cm]?[jt]sx?$").expect("pattern")
});

/// `namesSourceFile`: a source like `@app/src/order` that runs through a source root.
fn names_source_file(layout: &Layout, source: &str) -> bool {
    let named = layout.source_roots.iter().find_map(|root| {
        let root = format!("{root}/");
        let through = source.starts_with(&root) || source.contains(&format!("/{root}"));
        through.then(|| source.find(&root)).flatten()
    });
    named.is_some_and(|at| layout.is_source_file(&source[at..]))
}

fn is_below_test_root(layout: &Layout, path: &str) -> bool {
    layout.test_roots.iter().any(|root| {
        path.strip_prefix(root.as_str())
            .is_some_and(|below| below.is_empty() || below.starts_with('/'))
    })
}

/// `isProductionPath`.
fn is_production_path(layout: &Layout, resolved: &str) -> bool {
    layout
        .source_path_of(&format!("{}/", to_posix(resolved)))
        .is_some_and(|path| {
            !SUPPORT.is_match(&path) && !is_below_test_root(layout, &path) && !layout.is_test_file(&path)
        })
}

/// `path.resolve(path.dirname(file), source)`.
fn beside(file: &str, source: &str) -> PathBuf {
    lexical(&Path::new(file).with_file_name("").join(source))
}

pub fn is_production(project: &Project, file: &str, source: &str) -> bool {
    let is_relative = source.starts_with("./") || source.starts_with("../");
    names_source_file(&project.layout, source)
        || (is_relative && is_production_path(&project.layout, &beside(file, source).to_string_lossy()))
}

/// Whether one of the sources surely is production code. Without a described project nothing is sure.
pub fn reaches_production(context: &Context, sources: &[String]) -> bool {
    let Some(project) = context
        .setting("project")
        .and_then(|described| project_at(described).ok())
    else {
        return false;
    };
    let file = project.path_of(context.display());
    sources.iter().any(|source| is_production(&project, &file, source))
}
