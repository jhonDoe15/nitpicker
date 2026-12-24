mod annotated;
mod data;
mod judge;
mod roots;
mod values;
mod walk;

use super::flow::program::Program;
use super::races::check_then_write;
use super::report::Report;
use judge::Finding;
use roots::Kind;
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
    for (number, root) in roots::find(program, &world.tables).iter().enumerate() {
        let walk = Walk::of(&world, &root.flow);
        for column in walk.written {
            writers.entry(column).or_default().insert(number);
        }
        if root.kind != Kind::InsideThePublisher {
            let alone = (root.kind == Kind::Alone).then_some(number);
            found.extend(walk.found.into_iter().map(|finding| (finding, alone)));
        }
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
