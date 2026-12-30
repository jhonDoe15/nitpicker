//! `unchanged-search-in-loop`: a search of a graph or tree that every turn of a loop repeats, although nothing it reads
//! changes in the loop.
mod code;
mod flow;
mod judge;
mod search;
mod world;

use crate::typescript::support::each_file::{Check, Told, each_file, has_extension};
use crate::typescript::{EXTENSIONS, ParsedFile};
use flow::Flow;
use judge::Repeated;
use serde_json::{Map, json};
use std::collections::BTreeMap;
use world::World;

const COMMAND: &str = "unchanged-search-in-loop";
/// The longest call and list that a message repeats.
const LONGEST: usize = 60;
const LOOPS: [&str; 6] = ["for", "while", ".map(", ".some(", ".every(", "."];

fn considered(relative: &str) -> bool {
    let made = [".stories.", "__mocks__", ".d.ts", ".min."];
    has_extension(relative, EXTENSIONS) && !made.iter().any(|sign| relative.contains(sign))
}

fn short(text: &str) -> Option<&str> {
    Some(text).filter(|text| text.chars().count() <= LONGEST && !text.contains('\n'))
}

fn told(parsed: &ParsedFile, code: &code::Module, found: &Repeated) -> Told {
    let text = |id: code::Id| parsed.slice(code.nodes[id].start, code.nodes[id].end);
    let callee = text(found.callee);
    let call = short(text(found.call)).map_or_else(|| format!("{callee}(...)"), str::to_string);
    let list = found.list.and_then(|list| short(text(list)));
    let turning = list.map_or_else(|| "this loop".to_string(), |list| format!("the loop over `{list}`"));
    let inner = found
        .inner
        .as_ref()
        .map_or_else(String::new, |name| format!(", in `{name}`,"));
    let message = format!(
        "`{call}` searches a graph or tree again{inner} on every turn of {turning}, although nothing it reads \
         changes in that loop, so it finds the same each time. Call it once before the loop and use that answer in it."
    );
    Told {
        message,
        data: Map::from_iter([("subject".to_string(), json!(callee))]),
    }
}

fn found(parsed: &ParsedFile) -> BTreeMap<u32, Told> {
    let flow = Flow::new(World::of(parsed));
    let code = flow.world.module(0);
    let rows = judge::repeated(&flow);
    rows.iter()
        .map(|found| (code.nodes[found.call].start, told(parsed, &code, found)))
        .collect()
}

pub fn check() -> Check<Told> {
    let concerned = |text: &str| LOOPS.iter().any(|sign| text.contains(sign));
    Check {
        command: COMMAND,
        considered,
        concerned,
        found: |file| Some(found(file.parsed)),
    }
}

pub fn run(args: &[String]) {
    each_file(args, &check());
}
