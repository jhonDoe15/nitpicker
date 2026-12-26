mod annotated;
pub mod data;
mod judge;
mod roots;
mod values;
mod walk;

use super::flow::program::Program;
use super::races::check_then_write;
use super::report::Report;
use judge::Finding;
use roots::{Kind, Root};
use std::collections::{HashMap, HashSet};
use walk::{Until, Walk, World};

pub const RULE: &str = "LostUpdate";
const LIBRARIES: &[&str] = &[
    "org/springframework/data/repository/Repository",
    "jakarta/persistence/EntityManager",
    "javax/persistence/EntityManager",
    "org/springframework/jdbc/core/JdbcTemplate",
    "org/apache/ibatis/annotations/Mapper",
    "com/baomidou/mybatisplus/core/mapper/BaseMapper",
    "org/springframework/data/mongodb/core/MongoOperations",
];

#[derive(Default)]
struct Writers(HashMap<String, HashSet<usize>>);

impl Writers {
    fn add(&mut self, root: usize, columns: impl IntoIterator<Item = String>) {
        for column in columns {
            self.0.entry(column).or_default().insert(root);
        }
    }

    fn share(&self, finding: &Finding, alone: usize) -> bool {
        let others = |column: &String| {
            self.0
                .get(column)
                .is_some_and(|roots| roots.iter().any(|root| *root != alone))
        };
        finding.columns.iter().any(others)
    }
}

pub fn run(program: &Program, report: &mut Report, settings: &[String]) {
    if !LIBRARIES.iter().any(|class| program.index.library(class).is_some()) {
        return;
    }
    let world = roots::world(program, settings);
    let (found, writers) = walk_roots(&world, &roots::find(&world));
    let mut places = HashSet::new();
    for (finding, alone) in &found {
        let is_shared = alone.is_none_or(|alone| writers.share(finding, alone));
        if is_shared && places.insert((finding.flow.id, finding.index)) {
            add(report, finding);
        }
    }
}

/// What the methods with a sum find, with the number of each that runs alone, and which method writes what. The other
/// methods are only read while a finding still waits for a second writer.
fn walk_roots(world: &World, roots: &[Root]) -> (Vec<(Finding, Option<usize>)>, Writers) {
    let mut writers = Writers::default();
    let mut found: Vec<(Finding, Option<usize>)> = Vec::new();
    let mut unread: Vec<(usize, &Root)> = Vec::new();
    for (number, root) in roots.iter().enumerate().filter(|(_, root)| root.reached.data) {
        if !root.reached.sum {
            unread.push((number, root));
            continue;
        }
        let walk = Walk::of(world, &root.flow, Until::NothingToFind);
        if walk.has_nothing_to_find() {
            unread.push((number, root));
        }
        writers.add(number, walk.written);
        let alone = (root.kind == Kind::Alone).then_some(number);
        let findings = walk.found.into_iter().filter(|_| root.kind != Kind::InsideThePublisher);
        found.extend(findings.map(|finding| (finding, alone)));
    }
    for (number, root) in unread {
        let mut waiting = found.iter();
        if waiting.all(|(finding, alone)| alone.is_none_or(|alone| writers.share(finding, alone))) {
            break;
        }
        writers.add(number, Walk::of(world, &root.flow, Until::TheEnd).written);
    }
    (found, writers)
}

fn add(report: &mut Report, finding: &Finding) {
    let value = finding.values.join(", ");
    let detail = format!("{}|{value}", finding.flow.name());
    let mut facts = vec![("value", value.into()), ("library", finding.library.text().into())];
    facts.extend(finding.reason.facts());
    let store = finding.stored.as_ref();
    if store.is_some_and(|(flow, index)| report.reported(check_then_write::RULE, flow, *index)) {
        facts.push(("alsoReportedBy", check_then_write::RULE.into()));
    }
    report.add(RULE, &finding.flow, finding.index, detail, facts);
}
