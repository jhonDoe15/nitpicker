mod flow;
pub(crate) mod known;
mod message;
mod product;
mod value;

use crate::typescript::support::each_file::{Check, each_file, has_extension};
use crate::typescript::support::nodes::Nodes;
use crate::typescript::{EXTENSIONS, ParsedFile};
use flow::Flow;
use known::Known;
use std::collections::BTreeMap;
use value::Values;

const COMMAND: &str = "unrounded-cents";

fn rows(parsed: &ParsedFile, nodes: &Nodes) -> BTreeMap<u32, String> {
    let mut rows = BTreeMap::new();
    if !product::may_have(nodes) {
        return rows;
    }
    let known = Known::of(parsed, nodes);
    let values = Values { nodes, known: &known };
    let flow = Flow::new(nodes, &known);
    for product in product::all(nodes, &values) {
        let value = values.product(&product);
        if value.is_silent() {
            continue;
        }
        let sinks = flow.sinks(&product);
        if let Some((start, sink)) = message::chosen(&product, &value, &sinks) {
            rows.entry(start)
                .or_insert_with(|| message::message(nodes, &product, sink));
        }
    }
    rows
}

pub fn check() -> Check<String> {
    let considered = |relative: &str| has_extension(relative, EXTENSIONS);
    let concerned = |text: &str| text.contains("100") || text.contains("1e2");
    Check {
        command: COMMAND,
        considered,
        concerned,
        found: |file| Some(rows(file.parsed, file.nodes())),
    }
}

pub fn run(args: &[String]) {
    each_file(args, &check());
}
