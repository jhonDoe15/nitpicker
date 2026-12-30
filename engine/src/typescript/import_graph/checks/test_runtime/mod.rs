//! What each test runs of the production code: some of it, only its types, or nothing at all.
mod production;
mod reached;
mod references;
mod source_hash;
#[cfg(test)]
mod tests;

use super::view::{File, Import, LEFT_OUT, View, is_type_only};
use crate::project::by_code_units;
use crate::project::rows::Row;
use crate::typescript::import_graph::walk::dependencies::Dependency;
use crate::typescript::resolve::{is_config, take_unread};
use crate::typescript::runner::Project;
use crate::typescript::runner::layout::Layout;
use crate::typescript::runner::layout::roots::is_project_root;
use production::{Packages, Siblings, way_to};
use reached::{Edge, Reach};
use references::{Reference, references};
use regex::Regex;
use source_hash::whole_file_hash;
use std::collections::{BTreeMap, HashMap, HashSet};

const SUMMARY: &str = "test-runtime";
const DECLARATIONS: &str = ".d.ts";

fn is_dynamic(dependency: &Dependency) -> bool {
    dependency.dynamic || dependency.dependency_types.iter().any(|kind| kind.contains("dynamic"))
}

/// Tests that need no production code of the project: whole suites of their own kind, and what the config leaves out.
struct Skipped<'l> {
    layout: &'l Layout,
    contracts: Regex,
}

impl<'l> Skipped<'l> {
    fn new(layout: &'l Layout) -> Result<Skipped<'l>, String> {
        let roots: Vec<String> = layout.test_roots.iter().map(|root| regex::escape(root)).collect();
        let contracts = Regex::new(&format!("(?:^|/)(?:{})/contract(?:/|$)", roots.join("|")));
        Ok(Skipped {
            layout,
            contracts: contracts.map_err(|problem| format!("the test roots: {problem}"))?,
        })
    }

    fn takes(&self, test: &str) -> bool {
        self.layout.test_roots.iter().any(|root| is_project_root(root))
            || LEFT_OUT.is_match(test)
            || test.ends_with(DECLARATIONS)
            || self.layout.is_excluded(test)
            || self.layout.is_end_to_end_test(test)
            || self.contracts.is_match(test)
    }
}

struct Check<'c, 'g> {
    view: &'c View<'g>,
    project: &'c Project,
    siblings: Siblings<'c>,
    packages: Packages<'c>,
    known: HashSet<&'g str>,
}

impl<'c, 'g> Check<'c, 'g> {
    fn new(view: &'c View<'g>, project: &'c Project) -> Check<'c, 'g> {
        Check {
            view,
            project,
            siblings: Siblings::new(&project.root),
            packages: Packages::new(&project.layout),
            known: view.files.iter().map(|file| file.source).collect(),
        }
    }

    /// Whether the file is production code, of the project or of a package beside it.
    fn is_source(&self, file: &str) -> bool {
        let layout = &self.project.layout;
        layout
            .source_roots
            .iter()
            .any(|root| layout.is_source_under_root(file, root))
            || self.siblings.is_source(file)
    }

    /// The imports that lead to another file of the graph.
    fn followed<'f>(&self, file: &'f File<'g>) -> impl Iterator<Item = &'f Import<'g>> {
        let is_known = |import: &&Import| self.known.contains(import.target) && !import.target.ends_with(DECLARATIONS);
        file.imports.iter().filter(is_known)
    }

    fn graph_edges(&self, file: &File<'g>, named: &[Reference]) -> Vec<Edge> {
        let loaded: HashSet<&str> = named
            .iter()
            .filter(|named| named.dynamic)
            .map(|named| named.specifier.as_str())
            .collect();
        let edge = |import: &Import| {
            let dependency = import.dependency;
            let dynamic = is_dynamic(dependency) || loaded.contains(dependency.module.as_str());
            Edge {
                target: import.target.to_string(),
                runtime: dynamic || !is_type_only(dependency),
                dynamic,
            }
        };
        self.followed(file).map(edge).collect()
    }

    /// The imports of production code of other packages, which the graph does not follow.
    fn package_edges(&self, file: &File<'g>, named: &[Reference]) -> Vec<Edge> {
        let followed: HashSet<&str> = self
            .followed(file)
            .filter(|import| !import.dependency.could_not_resolve)
            .map(|import| import.dependency.module.as_str())
            .collect();
        let importer = self.project.root.join(file.source);
        let edge = |named: &Reference| {
            let is_package = !named.specifier.starts_with(['.', '/']) && !followed.contains(named.specifier.as_str());
            let target = is_package.then(|| self.packages.production_file(&named.specifier, &importer))??;
            Some(Edge {
                target: way_to(&self.project.root, &target),
                runtime: named.runtime,
                dynamic: false,
            })
        };
        named.iter().filter_map(edge).collect()
    }

    /// Every edge of the graph, and the files of other packages that count as production code.
    fn edges(&self) -> (HashMap<&'g str, Vec<Edge>>, HashSet<String>) {
        let mut targets = HashSet::new();
        let edges = self.view.files.iter().map(|file| {
            let is_source = self.is_source(file.source);
            let is_test = self.project.layout.is_runner_test_file(file.source);
            let text = (is_test || !is_source)
                .then(|| self.project.text(file.source).ok())
                .flatten();
            let named = text.map_or_else(Vec::new, |text| references(file.source, &text));
            let mut edges = self.graph_edges(file, if is_test { &named } else { &[] });
            if !is_source {
                let packages = self.package_edges(file, &named);
                targets.extend(packages.iter().map(|edge| edge.target.clone()));
                edges.extend(packages);
            }
            (file.source, edges)
        });
        (edges.collect(), targets)
    }
}

/// Where a test starts the application as a process of its own.
fn bridges(layout: &Layout) -> Vec<String> {
    let of_root = |root: &String| {
        let extensions = layout.extensions.entries.iter();
        let bridge = |extension: &String| format!("{root}/fixtures/app-process.{extension}");
        extensions
            .map(|extension| bridge(extension).trim_start_matches("./").to_string())
            .collect::<Vec<_>>()
    };
    layout.test_roots.iter().flat_map(of_root).collect()
}

fn summary_rows(categories: &BTreeMap<&str, u32>, [discovered, excluded, findings]: [usize; 3]) -> Vec<Row> {
    let count = |name: &str, value: usize| {
        let (identity, message) = (format!("summary:{name}"), format!("{name} summary"));
        Row::descriptive(SUMMARY, ".", identity, message).metric(name, value as f64)
    };
    let mut rows = vec![
        count("discoveredTests", discovered),
        count("analyzedTests", discovered - excluded),
        count("excludedTests", excluded),
        count("findings", findings),
    ];
    rows.extend(categories.iter().map(|(category, tests)| {
        let (identity, message) = (
            format!("category:{category}"),
            format!("Tests classified as {category}"),
        );
        Row::descriptive("category-count", ".", identity, message).metric(*category, f64::from(*tests))
    }));
    rows
}

fn names_bridge(text: &str, bridge: &str) -> bool {
    text.contains(bridge.rsplit('/').next().unwrap_or(bridge))
}

pub fn findings(view: &View, project: &Project) -> Result<Vec<Row>, String> {
    let layout = &project.layout;
    let skipped = Skipped::new(layout)?;
    let check = Check::new(view, project);
    take_unread();
    let (edges, packages) = check.edges();
    if let Some(config) = take_unread().filter(|file| is_config(file)) {
        return Err(format!("cannot tell where the imports lead in the files of {config}"));
    }
    let is_production = |file: &str| packages.contains(file) || check.is_source(file);
    let reach = Reach::new(&edges, &is_production);
    let bridges = bridges(layout);
    let mut tests: Vec<&str> = view
        .files
        .iter()
        .map(|file| file.source)
        .filter(|file| layout.is_runner_test_file(file))
        .collect();
    tests.sort_by(|left, right| by_code_units(left, right));
    let discovered = tests.len();
    tests.retain(|test| !skipped.takes(test));
    let mut categories: BTreeMap<&str, u32> = BTreeMap::new();
    let mut found = Vec::new();
    for test in &tests {
        let text = project.text(test)?;
        let is_started = |reached: &HashSet<&str>| {
            let mut bridges = bridges.iter();
            bridges.any(|bridge| reached.contains(bridge.as_str()) || names_bridge(&text, bridge))
        };
        let category = reach.category(test, is_started);
        *categories.entry(category.name()).or_default() += 1;
        if let Some(message) = category.message() {
            let identity = format!("test:{test}:source:{}", whole_file_hash(&text, test));
            found.push(Row::enforceable(category.name(), *test, identity, message));
        }
    }
    let mut rows = summary_rows(&categories, [discovered, discovered - tests.len(), found.len()]);
    rows.extend(found);
    Ok(rows)
}
