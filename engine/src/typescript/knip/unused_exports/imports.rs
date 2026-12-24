//! The imports of packages and of names that resolve to nothing, as `getImportsAndExports` collects them in
//! `imports.external` and `imports.unresolved`: where each one is written, whether it is type-only and whether the
//! resolver found a file.
use super::collect::SIDE_EFFECTS;
use oxc_ast::ast::Program;
use std::path::Path;

/// Which loop of `getImportsAndExports` adds an import; knip runs `staticImports`, then `staticExports`, then walks
/// the syntax tree.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Phase {
    Import,
    Export,
    Walk,
}

/// Where an import is written: the byte offset knip reports (`specifierPos ?? pos`), whether `isType` is set and the
/// loop that reads it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Site {
    pub at: u32,
    pub type_only: bool,
    pub phase: Phase,
}

impl Site {
    pub(super) fn new(at: u32, type_only: bool, phase: Phase) -> Site {
        Site { at, type_only, phase }
    }
}

/// One entry of `imports.external` (`resolved`) or `imports.unresolved`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Package {
    pub specifier: String,
    pub identifier: String,
    pub pos: usize,
    pub line: usize,
    pub col: usize,
    pub type_only: bool,
    pub resolved: bool,
    pub phase: Phase,
}

/// A module name as it is written, for the dependency checks, which resolve it with knip's own resolver: every
/// `addImport` call for a name that is no Node module, project files included.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::typescript::knip) struct Named {
    pub specifier: String,
    pub pos: usize,
    pub line: usize,
    pub col: usize,
    pub type_only: bool,
    pub(super) phase: Phase,
}

/// The modules a file names, in knip's order, and the constructs that name more than is listed here.
#[derive(Default, Debug)]
pub(in crate::typescript::knip) struct Names {
    pub named: Vec<Named>,
    pub gaps: Vec<&'static str>,
}

impl Names {
    /// The gaps to see before the walk: knip reads imports from comments wherever they are.
    pub(super) fn new(program: &Program, text: &str) -> Names {
        let mut names = Names::default();
        let comments = program.comments.iter();
        if comments.filter_map(|it| text.get(it.span.start as usize..it.span.end as usize)).any(names_a_module) {
            names.gap("an import in a comment");
        }
        names
    }

    /// A construct that names a package or a script in a way the dependency checks do not read.
    pub(super) fn gap(&mut self, reason: &'static str) {
        if !self.gaps.contains(&reason) {
            self.gaps.push(reason);
        }
    }

    /// JSX in a file knip parses without it: knip reads no more than the imports above it.
    pub(super) fn jsx(&mut self, file: &Path) {
        if file.extension().is_some_and(|extension| ["js", "mjs", "cjs"].iter().any(|plain| extension == *plain)) {
            self.gap("JSX in a file without a JSX extension");
        }
    }
}

fn names_a_module(comment: &str) -> bool {
    comment.contains("import(")
}

pub(super) fn identifier_of(identifier: Option<&str>) -> String {
    identifier.unwrap_or(SIDE_EFFECTS).to_string()
}

pub(super) fn to_json(packages: &[Package]) -> Vec<serde_json::Value> {
    packages
        .iter()
        .map(|item| {
            serde_json::json!({
                "specifier": item.specifier, "identifier": item.identifier, "pos": item.pos, "line": item.line,
                "col": item.col, "isTypeOnly": item.type_only, "resolved": item.resolved,
            })
        })
        .collect()
}
