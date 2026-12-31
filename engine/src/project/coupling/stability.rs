//! Parts of a project that depend on a part that changes more than they do, as `shared/rules/stability` finds them.
use super::cause::{Cause, Causes};
use super::{Edge, Files, instability};
use crate::project::rows::Row;
use std::collections::{HashMap, HashSet};

const RULE: &str = "stability-direction";

/// Where a file stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// The folder or package it is counted with.
    pub group: String,
    pub feature: Option<String>,
    /// Whether other features may import it.
    pub is_public: bool,
    /// Whether it puts the parts together, and so depends on what it must.
    pub wires: bool,
}

/// Whether two packages of one feature are compared, or two parts of the project.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Level {
    Package,
    Unit,
}

impl Place {
    /// The feature, or the group of a file outside the features.
    pub fn unit(&self) -> &str {
        self.feature.as_deref().unwrap_or(&self.group)
    }

    pub fn at(&self, level: Level) -> &str {
        match level {
            Level::Package => &self.group,
            Level::Unit => self.unit(),
        }
    }
}

pub struct Places<'g> {
    pub places: HashMap<&'g str, Place>,
    /// What a group is called: a folder, a package.
    pub noun: &'static str,
}

impl Places<'_> {
    pub fn label(&self, level: Level, file: &str) -> String {
        let place = &self.places[file];
        match (&place.feature, level) {
            (Some(feature), Level::Unit) => format!("feature {feature}"),
            _ => format!("{} {}", self.noun, place.group),
        }
    }
}

type Instabilities<'p> = HashMap<&'p str, f64>;

fn instabilities<'p>(edges: &[Edge<'p>], places: &'p Places<'p>, level: Level) -> Instabilities<'p> {
    let mut fans: HashMap<&str, (HashSet<&str>, HashSet<&str>)> = HashMap::new();
    for edge in edges {
        let source = places.places[edge.source].at(level);
        let target = places.places[edge.target].at(level);
        if source != target {
            fans.entry(target).or_default().0.insert(edge.source);
            fans.entry(source).or_default().1.insert(edge.target);
        }
    }
    fans.into_iter()
        .filter_map(|(name, (into, out_of))| Some((name, instability(into.len(), out_of.len())?)))
        .collect()
}

/// Two parts of which one depends on the other, with the first import that says so.
struct Pair<'p> {
    level: Level,
    source: &'p str,
    target: &'p str,
    edge: Edge<'p>,
}

struct Pairs<'p> {
    places: &'p Places<'p>,
    /// The groups of each feature that hold a public file, which stand for the feature as a whole.
    faces: HashMap<&'p str, HashSet<&'p str>>,
}

impl<'p> Pairs<'p> {
    fn new(places: &'p Places<'p>) -> Pairs<'p> {
        let mut faces: HashMap<&str, HashSet<&str>> = HashMap::new();
        for place in places.places.values().filter(|place| place.is_public) {
            if let Some(feature) = &place.feature {
                faces.entry(feature).or_default().insert(&place.group);
            }
        }
        Pairs { places, faces }
    }

    fn of(&self, edge: Edge<'p>) -> Option<Pair<'p>> {
        let (source, target) = (&self.places.places[edge.source], &self.places.places[edge.target]);
        let level = match &source.feature {
            Some(feature) if source.feature == target.feature => {
                let faces = self.faces.get(feature.as_str());
                let is_face = |place: &Place| faces.is_some_and(|faces| faces.contains(place.group.as_str()));
                if is_face(source) || is_face(target) {
                    return None;
                }
                Level::Package
            }
            _ => Level::Unit,
        };
        let (source, target) = (source.at(level), target.at(level));
        (source != target).then_some(Pair {
            level,
            source,
            target,
            edge,
        })
    }

    fn reported(&self, edges: &[Edge<'p>]) -> Vec<Pair<'p>> {
        let mut known = HashSet::new();
        edges
            .iter()
            .filter(|edge| !edge.type_only && !self.places.places[edge.source].wires)
            .filter_map(|edge| self.of(*edge))
            .filter(|pair| known.insert((pair.source, pair.target)))
            .collect()
    }
}

struct Direction<'p> {
    pair: Pair<'p>,
    instabilities: (f64, f64),
    delta: f64,
    cause: Cause,
}

impl Direction<'_> {
    fn rows(&self, places: &Places) -> [Row; 2] {
        let Pair {
            level,
            source,
            target,
            edge,
        } = &self.pair;
        let is_feature = |file: &str| *level == Level::Unit && places.places[file].feature.is_some();
        let message = if is_feature(edge.source) || is_feature(edge.target) {
            format!(
                "Keep feature dependencies pointing at more stable units: {} (instability {}) depends on {} \
                 (instability {}). Depend on the other side's public face, or move the code that joins them into the \
                 composition root.",
                places.label(Level::Unit, edge.source),
                self.instabilities.0,
                places.label(Level::Unit, edge.target),
                self.instabilities.1,
            )
        } else {
            format!("{source} depends on less stable package {target}")
        };
        let identity = format!("package-edge:{source}->{target}");
        [
            Row::enforceable(RULE, *source, identity.clone(), message.clone()).cause(&self.cause),
            Row::descriptive("stability-direction-metric", ".", identity, message)
                .metric("instabilityDelta", self.delta),
        ]
    }
}

/// The parts that depend on a less stable one, the widest gap first, each with its number.
pub fn rows(files: &Files, places: &Places) -> Vec<Row> {
    let by_level = |level| instabilities(&files.edges, places, level);
    let levels = HashMap::from([
        (Level::Package, by_level(Level::Package)),
        (Level::Unit, by_level(Level::Unit)),
    ]);
    let causes = Causes::new(files, places);
    let mut directions: Vec<Direction> = Pairs::new(places)
        .reported(&files.edges)
        .into_iter()
        .filter_map(|pair| {
            let known = &levels[&pair.level];
            let (source, target) = (known[pair.source], known[pair.target]);
            (source < target).then(|| Direction {
                cause: causes.of(pair.level, pair.source, pair.target),
                instabilities: (source, target),
                delta: super::rounded(target - source),
                pair,
            })
        })
        .collect();
    directions.sort_by(|left, right| right.delta.total_cmp(&left.delta));
    directions.iter().flat_map(|direction| direction.rows(places)).collect()
}
