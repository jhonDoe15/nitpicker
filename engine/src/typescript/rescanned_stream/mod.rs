//! `rescanned-stream-text`: a message that arrives in chunks and is searched, copied or parsed again from its start for
//! every chunk, where the code shows that the message can be long.
mod adds;
mod long;
mod looks;
mod message;
mod once;
mod sources;
mod waits;

use crate::typescript::ParsedFile;
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use crate::typescript::support::nodes::Nodes;
use sources::Sources;
use std::collections::BTreeMap;

const COMMAND: &str = "rescanned-stream-text";
const EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

fn rows(parsed: &ParsedFile, nodes: &Nodes) -> BTreeMap<u32, String> {
    let sources = Sources::of(nodes);
    let lengths = long::Lengths::of(&sources, parsed.text);
    let mut rows = BTreeMap::new();
    for add in adds::all(&sources) {
        if add.chunk.origin.is_none() && !lengths.awaits(&sources, &add.place) {
            continue;
        }
        let looks = looks::Looks::of(&sources, &lengths, &add);
        let Some(reason) = long::reason(&sources, &lengths, &add, &looks) else {
            continue;
        };
        let collected = add.join != adds::Join::Text && once::is_only_collected(&sources, &add);
        let one_line = reason == long::Reason::Lines && once::takes_one_line(&sources, &add);
        if one_line || collected || once::waits_for_one(&sources, &add) || long::is_bounded(&sources, &lengths, &add) {
            continue;
        }
        if let Some(message) = message::of(&add, &looks, reason) {
            rows.entry(add.at).or_insert(message);
        }
    }
    rows
}

pub fn check() -> Check<String> {
    let considered = |relative: &str| has_extension(relative, &EXTENSIONS);
    let concerned = |text: &str| {
        ['+'].iter().any(|sign| text.contains(*sign)) || ["concat", "${", "..."].iter().any(|sign| text.contains(sign))
    };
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
