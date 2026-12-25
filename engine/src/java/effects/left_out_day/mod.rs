mod columns;
mod eval;
mod exprs;
mod judge;
mod queries;

use super::flow::program::Program;
use super::report::Report;
use crate::java::bytecode::code::Operand;
use columns::holds::Holds;
use eval::Eval;
use judge::Judge;
use queries::Queries;
use std::collections::BTreeMap;

pub const RULE: &str = "LastDayLeftOut";
const DAY: &str = "java/time/LocalDate";
const CONVERSIONS: &[&str] = &["atStartOfDay", "atTime"];
const JOINS: &str = "of";
/// The names of the calls below: a class that calls none of them is not looked into.
const CALLED: &[&str] = &["atStartOfDay", "atTime", JOINS];

fn converts_a_day(program: &Program) -> bool {
    program
        .index
        .project_classes()
        .iter()
        .filter(|class| class.named().calls_any(CALLED))
        .flat_map(|class| &class.class.methods)
        .any(|method| {
            let nodes = method.code.as_ref().map_or(&[][..], |code| &code.nodes);
            nodes
                .iter()
                .filter_map(|node| node.insn())
                .any(|insn| match &insn.operand {
                    Operand::Method(call) => {
                        &*call.owner == DAY && CONVERSIONS.contains(&&*call.name)
                            || &*call.name == JOINS
                                && call.desc.starts_with("(Ljava/time/LocalDate;Ljava/time/LocalTime;")
                    }
                    _ => false,
                })
        })
}

pub fn run(program: &Program, report: &mut Report, shared: bool) {
    if !converts_a_day(program) {
        return;
    }
    let eval = Eval::new(program);
    let queries = Queries::new(&eval);
    let holds = Holds::default();
    let mut judge = Judge::new(&eval, shared);
    let mut found = BTreeMap::new();
    for flow in eval.flows.iter().filter(|flow| flow.analyzed()) {
        for range in queries.ranges(flow) {
            let places = judge.judge(&range);
            if !places.is_empty() && holds.is_a_moment(&eval, &range.column) {
                for one in places {
                    found.entry(one.place).or_insert((one, range.column.shown.clone()));
                }
            }
        }
    }
    for (one, value) in found.values().filter(|(one, _)| !judge.is_read_elsewhere(one)) {
        let Some(flow) = eval.flows.iter().find(|flow| flow.id == one.place.flow) else {
            continue;
        };
        let detail = format!("{}|{value}", flow.name());
        let facts = vec![("value", value.clone().into()), ("reason", one.reason.text().into())];
        report.add(RULE, flow, one.place.index, detail, facts);
    }
}
