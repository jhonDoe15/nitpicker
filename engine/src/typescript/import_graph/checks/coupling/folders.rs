//! Folders that depend on each other in a circle, unless the circle is the one the rule about features reports.
use super::Shipped;
use crate::engine::collation::locale_compare;
use crate::project::coupling::cause::folder_of;
use crate::project::coupling::{Edge, Files};
use crate::project::cycles::strongly_connected;
use crate::project::exceptions::Exceptions;
use crate::project::exceptions::sentence::Entry;
use crate::project::features::Roles;
use crate::project::rows::Row;
use std::collections::{HashMap, HashSet};

const RULE: &str = "package-cycle";
const LISTED: usize = 5;

fn is_nested(left: &str, right: &str) -> bool {
    let below = |file: &str, folder: &str| file.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'));
    left == right || below(left, right) || below(right, left)
}

/// The folders of the files, each with the file that stands for it, which is the first.
struct Folders<'g> {
    names: Vec<&'g str>,
    anchors: HashMap<&'g str, &'g str>,
}

impl<'g> Folders<'g> {
    fn new(files: &Files<'g>) -> Folders<'g> {
        let mut sorted = files.names.clone();
        sorted.sort_by(|left, right| locale_compare(left, right));
        let mut folders = Folders {
            names: Vec::new(),
            anchors: HashMap::new(),
        };
        for file in sorted {
            let folder = folder_of(file);
            folders.anchors.entry(folder).or_insert_with(|| {
                folders.names.push(folder);
                file
            });
        }
        folders
    }
}

/// What explains a circle of features: imports that make a circle of files, which the rule about features reports,
/// and those of files that do not ship.
struct Explained<'g> {
    features: HashSet<String>,
    imports: HashSet<(&'g str, &'g str)>,
}

impl<'g> Explained<'g> {
    fn new(edges: &[Edge<'g>], roles: &Roles, shipped: &Shipped) -> Explained<'g> {
        let mut known = HashSet::new();
        let ends = edges.iter().flat_map(|edge| [edge.source, edge.target]);
        let files: Vec<&str> = ends.filter(|file| known.insert(*file)).collect();
        let circles = strongly_connected(&files, edges.iter().map(|edge| (edge.source, edge.target)));
        let circle_of: HashMap<&str, usize> = circles
            .iter()
            .enumerate()
            .flat_map(|(circle, members)| members.iter().map(move |member| (*member, circle)))
            .collect();
        let is_explained = |edge: &&Edge| {
            let circle = circle_of.get(edge.source);
            (circle.is_some() && circle == circle_of.get(edge.target)) || !shipped.takes(edge.source)
        };
        let features = files
            .iter()
            .filter_map(|file| Some(roles.of(file).feature()?.directory.clone()));
        Explained {
            features: features.collect(),
            imports: edges
                .iter()
                .filter(is_explained)
                .map(|edge| (edge.source, edge.target))
                .collect(),
        }
    }

    /// Whether the folders belong to several features and make no circle without those imports.
    fn explains(&self, members: &[&str], between: &[Edge], features: &[Option<String>]) -> bool {
        let Some(features) = features.iter().cloned().collect::<Option<HashSet<String>>>() else {
            return false;
        };
        let inside: HashSet<&str> = members.iter().copied().collect();
        let left = between
            .iter()
            .filter(|edge| !self.imports.contains(&(edge.source, edge.target)))
            .map(|edge| (folder_of(edge.source), folder_of(edge.target)))
            .filter(|(source, target)| inside.contains(source) && inside.contains(target));
        features.len() > 1 && features.is_subset(&self.features) && strongly_connected(members, left).is_empty()
    }
}

fn row(folder: &str, members: &[&str], anchor: &str) -> Row {
    let others: Vec<&str> = members.iter().copied().filter(|other| *other != folder).collect();
    let mut listed = others[..others.len().min(LISTED)].join(", ");
    if others.len() > LISTED {
        listed = format!("{listed} and {} more", others.len() - LISTED);
    }
    let entry = Entry {
        rule: RULE,
        path: anchor,
        ..Entry::default()
    };
    let message = format!(
        "Folder {folder} is in a dependency cycle with {listed}. Move the shared types down into one of them, or \
         invert one dependency behind an interface. {}",
        entry.sentence()
    );
    Row::enforceable(RULE, anchor, format!("cycle:{folder}"), message)
}

/// A finding for each folder of a circle that imports at run time make.
pub fn rows(files: &Files, roles: &Roles, (exceptions, shipped): (&Exceptions, &Shipped)) -> Vec<Row> {
    let runtime = files
        .edges
        .iter()
        .filter(|edge| !edge.type_only && edge.source != edge.target);
    let runtime: Vec<Edge> = runtime.copied().collect();
    let between = runtime
        .iter()
        .filter(|edge| !is_nested(folder_of(edge.source), folder_of(edge.target)));
    let between: Vec<Edge> = between.copied().collect();
    let folders = Folders::new(files);
    let links = between
        .iter()
        .map(|edge| (folder_of(edge.source), folder_of(edge.target)));
    let circles = strongly_connected(&folders.names, links);
    if circles.is_empty() {
        return Vec::new();
    }
    let explained = Explained::new(&runtime, roles, shipped);
    let feature_of = |folder: &&str| Some(roles.of(folders.anchors[folder]).feature()?.directory.clone());
    circles
        .iter()
        .filter(|members| {
            let features: Vec<Option<String>> = members.iter().map(feature_of).collect();
            !explained.explains(members, &between, &features)
        })
        .flat_map(|members| members.iter().map(move |folder| (*folder, members)))
        .map(|(folder, members)| (folder, members, folders.anchors[folder]))
        .filter(|(.., anchor)| !exceptions.excepts(RULE, &[anchor]))
        .map(|(folder, members, anchor)| row(folder, members, anchor))
        .collect()
}
