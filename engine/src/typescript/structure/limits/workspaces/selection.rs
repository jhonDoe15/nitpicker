//! Which tests the root of a workspace runs itself, as its test config or its test script says.
use super::glob::Glob;
use crate::project::patterns::js_regex;
use crate::typescript::runner::Project;
use crate::typescript::runner::manifest::Manifest;
use crate::typescript::structure::limits::parsed::of_file;
use crate::typescript::structure::shape::Shape;
use crate::typescript::tree::ROOT;
use oxc_ast::AstKind;
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectProperty, PropertyKey, PropertyKind};
use regex::Regex;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::LazyLock;

const CONFIGS: [&str; 3] = ["vitest", "vite", "jest"];
const CONFIG_EXTENSIONS: [&str; 6] = ["ts", "mts", "cts", "js", "mjs", "cjs"];
const VITEST_OPTIONS: &str = "test";

static RUNNER: LazyLock<Regex> = LazyLock::new(|| js_regex(r"\b(?:vitest|jest)\b", false));
static WORKSPACE_RUNNER: LazyLock<Regex> =
    LazyLock::new(|| js_regex(r"--workspaces?\b|\s-r\b|--recursive\b|\b(?:turbo|nx|lerna)\b", false));
static CONFIG_FILE: LazyLock<Regex> = LazyLock::new(|| js_regex(r"\.config\.[cm]?[jt]s$", false));

/// A list of globs in a config.
#[derive(Default)]
pub enum Listed {
    #[default]
    Absent,
    /// One that only running the config would tell.
    Unknown,
    Globs(Vec<String>),
}

#[derive(Default)]
pub struct Selection {
    projects: Listed,
    include: Listed,
}

fn name<'a>(shape: &Shape<'_, 'a>, property: &ObjectProperty<'a>) -> Option<String> {
    let is_plain = property.kind == PropertyKind::Init && !property.method && !property.shorthand && !property.computed;
    let is_name = matches!(
        property.key,
        PropertyKey::StaticIdentifier(_) | PropertyKey::StringLiteral(_)
    );
    (is_plain && is_name).then(|| shape.key_text(&property.key, false))
}

fn owner(shape: &Shape, property: u32) -> Option<String> {
    let object = shape.tree.parent(property)?;
    match shape.parent_kind(object)? {
        AstKind::ObjectProperty(owner) => name(shape, owner),
        _ => None,
    }
}

fn globs(shape: &Shape, value: &Expression) -> Listed {
    let Expression::ArrayExpression(list) = value else {
        return Listed::Unknown;
    };
    let text = |element: &ArrayExpressionElement| match element {
        ArrayExpressionElement::StringLiteral(literal) => Some(shape.file.halves.string(literal.value)),
        ArrayExpressionElement::TemplateLiteral(literal) => match literal.quasis.as_slice() {
            [whole] => Some(shape.file.halves.template(whole)),
            _ => None,
        },
        _ => None,
    };
    let texts: Option<Vec<String>> = list.elements.iter().map(text).collect();
    texts.map_or(Listed::Unknown, Listed::Globs)
}

/// The list called `wanted`, the outermost one of several, in the object called `within` when one is asked for.
fn listed(shape: &Shape, wanted: &str, within: Option<&str>) -> Listed {
    let top = |at: &u32| shape.tree.nodes[*at as usize].parent == ROOT;
    let mut pending: VecDeque<u32> = (0..shape.tree.nodes.len() as u32).filter(top).collect();
    while let Some(at) = pending.pop_front() {
        if let AstKind::ObjectProperty(property) = shape.kind(at)
            && name(shape, property).as_deref() == Some(wanted)
            && within.is_none_or(|within| owner(shape, at).as_deref() == Some(within))
        {
            return globs(shape, &property.value);
        }
        pending.extend(shape.tree.children(at));
    }
    Listed::Absent
}

fn of_config(shape: &Shape, is_jest: bool) -> Selection {
    if is_jest {
        return Selection {
            projects: listed(shape, "projects", None),
            include: Listed::Absent,
        };
    }
    Selection {
        projects: listed(shape, "projects", Some(VITEST_OPTIONS)),
        include: listed(shape, "include", Some(VITEST_OPTIONS)),
    }
}

/// The value at a path of fields of a manifest.
pub fn field<'m>(manifest: Option<&'m Manifest>, path: &[&str]) -> Option<&'m Value> {
    let (first, rest) = path.split_first()?;
    let value = manifest?.json.as_ref()?.get(*first)?;
    rest.iter().try_fold(value, |value, name| value.get(*name))
}

/// The texts of a list, what else it holds left out.
pub fn texts(value: Option<&Value>) -> Vec<String> {
    let list = value.and_then(Value::as_array).into_iter().flatten();
    list.filter_map(Value::as_str).map(String::from).collect()
}

impl Selection {
    /// What the root runs, `None` when it runs no tests itself. A config without a tree may run all of them.
    pub fn of(project: &Project, manifest: Option<&Manifest>) -> Result<Option<Selection>, String> {
        let names = CONFIGS
            .iter()
            .flat_map(|name| CONFIG_EXTENSIONS.map(|extension| format!("{name}.config.{extension}")));
        if let Some(config) = names.into_iter().find(|name| project.root.join(name).exists()) {
            let is_jest = config.starts_with("jest.");
            let read = of_file(project, &config, |shape| of_config(shape, is_jest))?;
            return Ok(Some(read.unwrap_or_default()));
        }
        if let Some(jest) = field(manifest, &["jest"]) {
            let projects = jest.get("projects").filter(|projects| projects.is_array());
            return Ok(Some(Selection {
                projects: projects.map_or(Listed::Absent, |projects| Listed::Globs(texts(Some(projects)))),
                include: Listed::Absent,
            }));
        }
        let script = field(manifest, &["scripts", "test"])
            .and_then(Value::as_str)
            .unwrap_or("");
        let runs = RUNNER.is_match(script) && !WORKSPACE_RUNNER.is_match(script);
        Ok(runs.then(Selection::default))
    }

    /// Whether the tests of a package are among them.
    pub fn collects(&self, package: &str, tests: &[&str]) -> bool {
        match (&self.projects, &self.include) {
            (Listed::Unknown, _) | (_, Listed::Unknown) => true,
            (Listed::Globs(projects), _) => {
                let mut projects = projects.iter().filter(|project| !project.starts_with('!'));
                projects.any(|project| names_package(project, package))
            }
            (Listed::Absent, Listed::Globs(include)) => {
                let include: Vec<Glob> = include.iter().map(|glob| Glob::new(below_here(glob))).collect();
                tests.iter().any(|test| include.iter().any(|glob| glob.is_match(test)))
            }
            (Listed::Absent, Listed::Absent) => true,
        }
    }
}

fn below_here(glob: &str) -> &str {
    glob.strip_prefix("./").unwrap_or(glob)
}

/// Whether an entry of `projects` is the package, or a config file in it.
fn names_package(entry: &str, package: &str) -> bool {
    let entry = below_here(entry.strip_prefix("<rootDir>/").unwrap_or(entry));
    let entry = entry.strip_suffix('/').unwrap_or(entry);
    let folder = if CONFIG_FILE.is_match(entry) {
        entry.rsplit_once('/').map_or(".", |(folder, _)| folder)
    } else {
        entry
    };
    Glob::new(folder).is_match(package)
}
