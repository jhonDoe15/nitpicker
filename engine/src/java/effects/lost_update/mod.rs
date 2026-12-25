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
use walk::Walk;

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

pub fn run(program: &Program, report: &mut Report, settings: &[String]) {
    if !LIBRARIES.iter().any(|class| program.index.library(class).is_some()) {
        return;
    }
    let world = roots::world(program, settings);
    let mut writers: HashMap<String, HashSet<usize>> = HashMap::new();
    let mut found: Vec<(Finding, Option<usize>)> = Vec::new();
    let roots = roots::find(&world);
    let (judged, others): (Vec<_>, Vec<_>) =
        roots.iter().enumerate().filter(|(_, root)| root.reached.data).partition(|(_, root)| root.reached.sum);
    let mut walked = |number: usize, root: &Root| {
        let walk = Walk::of(&world, &root.flow);
        for column in walk.written {
            writers.entry(column).or_default().insert(number);
        }
        walk.found
    };
    for (number, root) in judged {
        let alone = (root.kind == Kind::Alone).then_some(number);
        let findings = walked(number, root).into_iter().filter(|_| root.kind != Kind::InsideThePublisher);
        found.extend(findings.map(|finding| (finding, alone)));
    }
    if found.iter().any(|(_, alone)| alone.is_some()) {
        others.into_iter().for_each(|(number, root)| drop(walked(number, root)));
    }
    let shared = |finding: &Finding, alone: usize| {
        let others = |column: &String| writers.get(column).is_some_and(|roots| roots.iter().any(|root| *root != alone));
        finding.columns.iter().any(others)
    };
    let mut places = HashSet::new();
    for (finding, alone) in &found {
        if alone.is_some_and(|alone| !shared(finding, alone)) || !places.insert((finding.flow.id, finding.index)) {
            continue;
        }
        let value = finding.values.join(", ");
        let detail = format!("{}|{value}", finding.flow.name);
        let mut facts = vec![("value", value.into()), ("library", finding.library.text().into())];
        facts.extend(finding.reason.facts());
        let store = finding.stored.as_ref();
        if store.is_some_and(|(flow, index)| report.reported(check_then_write::RULE, flow, *index)) {
            facts.push(("alsoReportedBy", check_then_write::RULE.into()));
        }
        report.add(RULE, &finding.flow, finding.index, detail, facts);
    }
}
