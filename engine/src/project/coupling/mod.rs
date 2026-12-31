//! How the files and folders of a project depend on each other, in numbers, as `shared/rules/coupling` counts it.
pub mod cause;
pub mod stability;
#[cfg(test)]
mod tests;

use super::rows::Row;
use crate::engine::collation::locale_compare;
use std::collections::{HashMap, HashSet};

/// One file's imports of another, taken together. They are types only when each of them is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge<'g> {
    pub source: &'g str,
    pub target: &'g str,
    pub type_only: bool,
}

/// The files of a source root, and the imports between them, each pair once.
pub struct Files<'g> {
    pub names: Vec<&'g str>,
    pub edges: Vec<Edge<'g>>,
}

/// To four places, as every ratio is reported.
pub fn rounded(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

fn ratio(part: usize, whole: usize) -> Option<f64> {
    (whole > 0).then(|| rounded(part as f64 / whole as f64))
}

fn count(value: usize) -> Option<f64> {
    Some(value as f64)
}

fn instability(fan_in: usize, fan_out: usize) -> Option<f64> {
    ratio(fan_out, fan_in + fan_out)
}

type Values = Vec<(&'static str, Option<f64>)>;

/// A row for each value there is, named by `row` from the value's name.
fn metrics(values: Values, row: impl Fn(&str) -> Row) -> impl Iterator<Item = Row> {
    values
        .into_iter()
        .filter_map(move |(name, value)| Some(row(name).metric(name, value?)))
}

#[derive(Default)]
struct Fans<'g> {
    into: HashMap<&'g str, usize>,
    out_of: HashMap<&'g str, usize>,
}

impl<'g> Fans<'g> {
    fn of<'e>(edges: impl Iterator<Item = &'e Edge<'g>>) -> Fans<'g>
    where
        'g: 'e,
    {
        let mut fans = Fans::default();
        for edge in edges {
            *fans.into.entry(edge.target).or_default() += 1;
            *fans.out_of.entry(edge.source).or_default() += 1;
        }
        fans
    }

    fn at(&self, file: &str) -> (usize, usize) {
        let count = |fan: &HashMap<&str, usize>| fan.get(file).copied().unwrap_or_default();
        (count(&self.into), count(&self.out_of))
    }
}

/// The numbers of the whole, with those of its runtime and type-only imports.
pub fn summary_rows(files: &Files, packages: usize) -> Vec<Row> {
    let type_only = files.edges.iter().filter(|edge| edge.type_only).count();
    let values = vec![
        ("modules", count(files.names.len())),
        ("dependencies", count(files.edges.len())),
        ("runtimeDependencies", count(files.edges.len() - type_only)),
        ("typeOnlyDependencies", count(type_only)),
        ("packages", count(packages)),
    ];
    let row = |name: &str| Row::descriptive("coupling", ".", format!("summary:{name}"), format!("{name} summary"));
    metrics(values, row).collect()
}

pub fn file_rows(files: &Files) -> Vec<Row> {
    let all = Fans::of(files.edges.iter());
    let runtime = Fans::of(files.edges.iter().filter(|edge| !edge.type_only));
    let rows = |file: &&str| {
        let file = file.to_string();
        let (fan_in, fan_out) = all.at(&file);
        let (runtime_in, runtime_out) = runtime.at(&file);
        let values = vec![
            ("fanIn", count(fan_in)),
            ("fanOut", count(fan_out)),
            ("totalCoupling", count(fan_in + fan_out)),
            ("instability", instability(fan_in, fan_out)),
            ("runtimeFanIn", count(runtime_in)),
            ("runtimeFanOut", count(runtime_out)),
            ("runtimeInstability", instability(runtime_in, runtime_out)),
        ];
        metrics(values, move |name| {
            let message = format!("{name} for {file}");
            Row::descriptive("module-coupling", file.clone(), format!("module:{name}"), message)
        })
    };
    files.names.iter().flat_map(rows).collect()
}

/// The files of one package, the imports among them, and the files outside that import them or that they import.
#[derive(Default)]
pub struct Package<'g> {
    members: Vec<&'g str>,
    inner: Vec<(&'g str, &'g str)>,
    into: HashSet<&'g str>,
    out_of: HashSet<&'g str>,
}

/// The packages by name.
pub fn packages<'g>(files: &Files<'g>, package_of: impl Fn(&str) -> String) -> Vec<(String, Package<'g>)> {
    let names: HashMap<&str, String> = files.names.iter().map(|file| (*file, package_of(file))).collect();
    let mut packages: HashMap<&str, Package> = HashMap::new();
    for file in &files.names {
        packages.entry(&names[file]).or_default().members.push(file);
    }
    for edge in &files.edges {
        let (source, target) = (&names[edge.source], &names[edge.target]);
        if source == target {
            let package = packages.entry(source).or_default();
            package.inner.push((edge.source, edge.target));
        } else {
            packages.entry(source).or_default().out_of.insert(edge.target);
            packages.entry(target).or_default().into.insert(edge.source);
        }
    }
    let mut packages: Vec<(String, Package)> = packages
        .into_iter()
        .map(|(name, package)| (name.to_string(), package))
        .collect();
    packages.sort_by(|(left, _), (right, _)| locale_compare(left, right).then_with(|| left.cmp(right)));
    packages
}

/// How many files each group of a package has whose files are joined by imports, whatever their direction.
fn component_sizes(package: &Package) -> Vec<usize> {
    let mut next: HashMap<&str, Vec<&str>> = HashMap::new();
    for (source, target) in &package.inner {
        next.entry(source).or_default().push(target);
        next.entry(target).or_default().push(source);
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut sizes = Vec::new();
    for start in &package.members {
        if !seen.insert(start) {
            continue;
        }
        let (mut open, mut size) = (vec![*start], 0);
        while let Some(file) = open.pop() {
            size += 1;
            let around = next.get(file).into_iter().flatten().copied();
            open.extend(around.filter(|other| seen.insert(other)));
        }
        sizes.push(size);
    }
    sizes
}

pub fn package_rows(packages: &[(String, Package)]) -> Vec<Row> {
    let rows = |(name, package): &(String, Package)| {
        let name = name.clone();
        let members = package.members.len();
        let (fan_in, fan_out) = (package.into.len(), package.out_of.len());
        let sizes = component_sizes(package);
        let largest = sizes.iter().copied().max().unwrap_or_default();
        let values = vec![
            ("modules", count(members)),
            ("fanIn", count(fan_in)),
            ("fanOut", count(fan_out)),
            ("instability", instability(fan_in, fan_out)),
            ("internalEdges", count(package.inner.len())),
            ("edgeDensity", ratio(package.inner.len(), members * (members - 1))),
            ("connectedComponents", count(sizes.len())),
            ("largestComponentShare", ratio(largest, members)),
        ];
        metrics(values, move |metric| {
            let message = format!("{metric} for package {name}");
            Row::descriptive("package-coupling", ".", format!("package:{name}:{metric}"), message)
        })
    };
    packages.iter().flat_map(rows).collect()
}
