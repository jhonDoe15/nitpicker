//! What a stability finding rests on: the folders of the part that depends, and the parts around both that weigh most.
//! A run on a change tells from it which edit moved the numbers of parts the change left alone.
use super::Files;
use super::stability::{Level, Places};
use crate::engine::collation::locale_compare;
use crate::project::by_code_units;
use serde::Serialize;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const LISTED_FOLDERS: usize = 10;
const LISTED_UNITS: usize = 10;
const SAMPLED_FILES: usize = 3;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CauseUnit {
    pub unit: String,
    pub folders: Vec<String>,
    pub files: Vec<String>,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cause {
    pub folders: Vec<String>,
    pub units: Vec<CauseUnit>,
}

pub fn folder_of(file: &str) -> &str {
    file.rsplit_once('/').map_or(".", |(folder, _)| folder)
}

/// How many imports join a part to each part around it.
type Weights<'p> = Rc<HashMap<&'p str, usize>>;

struct Index<'p> {
    level: Level,
    /// The files of each part, in the order of the files.
    members: HashMap<&'p str, Vec<&'p str>>,
    weights: RefCell<HashMap<&'p str, Weights<'p>>>,
}

pub struct Causes<'p> {
    places: &'p Places<'p>,
    around: HashMap<&'p str, HashSet<&'p str>>,
    indexes: [Index<'p>; 2],
}

fn sorted<'p>(names: impl Iterator<Item = &'p str>) -> Vec<&'p str> {
    let mut names: Vec<&str> = names.collect();
    names.sort_by(|left, right| by_code_units(left, right));
    names.dedup();
    names
}

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(ToString::to_string).collect()
}

/// The parts with the most weight, of the same weight the one whose name comes first.
fn heaviest<'p>(weights: impl Iterator<Item = (&'p str, usize)>) -> Vec<&'p str> {
    let mut weights: Vec<(&str, usize)> = weights.collect();
    weights.sort_by(|(left, weight), (right, other)| other.cmp(weight).then_with(|| by_code_units(left, right)));
    weights.into_iter().take(LISTED_UNITS).map(|(name, _)| name).collect()
}

impl<'p> Causes<'p> {
    pub fn new(files: &Files<'p>, places: &'p Places<'p>) -> Causes<'p> {
        let mut around: HashMap<&str, HashSet<&str>> = HashMap::new();
        for edge in &files.edges {
            around.entry(edge.source).or_default().insert(edge.target);
            around.entry(edge.target).or_default().insert(edge.source);
        }
        let index = |level| {
            let mut members: HashMap<&str, Vec<&str>> = HashMap::new();
            for file in &files.names {
                members.entry(places.places[file].at(level)).or_default().push(file);
            }
            Index {
                level,
                members,
                weights: RefCell::default(),
            }
        };
        Causes {
            places,
            around,
            indexes: [index(Level::Package), index(Level::Unit)],
        }
    }

    fn weights(&self, index: &Index<'p>, unit: &'p str) -> Weights<'p> {
        if let Some(known) = index.weights.borrow().get(unit) {
            return known.clone();
        }
        let mut weights: HashMap<&str, usize> = HashMap::new();
        for file in &index.members[unit] {
            for other in self.around.get(file).into_iter().flatten() {
                *weights.entry(self.places.places[other].at(index.level)).or_default() += 1;
            }
        }
        weights.remove(unit);
        let weights = Rc::new(weights);
        index.weights.borrow_mut().insert(unit, weights.clone());
        weights
    }

    fn unit(&self, index: &Index<'p>, unit: &str) -> CauseUnit {
        let members = &index.members[unit];
        let folders = sorted(members.iter().map(|file| folder_of(file)));
        let files = sorted(members.iter().copied());
        CauseUnit {
            unit: self.places.label(index.level, members[0]),
            folders: owned(&folders[..folders.len().min(LISTED_FOLDERS)]),
            files: owned(&files[..files.len().min(SAMPLED_FILES)]),
            count: files.len(),
        }
    }

    pub fn of(&self, level: Level, source: &'p str, target: &'p str) -> Cause {
        let index = &self.indexes[usize::from(level == Level::Unit)];
        let (from_source, from_target) = (self.weights(index, source), self.weights(index, target));
        let around = |weights: &Weights<'p>| heaviest(weights.iter().map(|(name, weight)| (*name, *weight)));
        let mut listed: HashSet<&str> = [around(&from_source), around(&from_target)]
            .concat()
            .into_iter()
            .collect();
        listed.insert(target);
        listed.remove(source);
        let weight = |unit: &'p str| {
            let of = |weights: &Weights| weights.get(unit).copied().unwrap_or_default();
            let weight = if unit == target {
                usize::MAX
            } else {
                of(&from_source) + of(&from_target)
            };
            (unit, weight)
        };
        let mut units: Vec<CauseUnit> = heaviest(listed.into_iter().map(weight))
            .into_iter()
            .map(|unit| self.unit(index, unit))
            .collect();
        units.sort_by(|left, right| locale_compare(&left.unit, &right.unit));
        let folders = sorted(index.members[source].iter().map(|file| folder_of(file)));
        Cause {
            folders: owned(&folders),
            units,
        }
    }
}
