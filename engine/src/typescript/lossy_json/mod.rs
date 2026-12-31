//! A declared type on a value that was read from JSON says that a member is something JSON cannot hold, such as a
//! `Date`, and something uses it as one.
mod flow;
mod message;
mod project;
mod reads;
mod types;

use crate::cli::typescript::ListedProject;
use crate::stated::facts::is_test;
use crate::typescript::ParsedFile;
use crate::typescript::row_fetches::find::Module;
use crate::typescript::support::each_file::{Check, Told, each_file, has_extension};
use flow::{Flow, Trail, Use};
use project::{File, with_path};
use reads::{Read, Start};
use serde_json::{Map, json};
use std::collections::BTreeMap;
use types::Lost;

const COMMAND: &str = "lossy-json-type";
const EXTENSIONS: [&str; 4] = ["ts", "tsx", "mts", "cts"];
const SUPPORT: [&str; 6] = [".stories.", ".d.ts", "__mocks__", "__mock__", "/mocks/", ".mock."];
/// Text that a file holds when it may give a JSON value a type.
const SIGNS: [&str; 6] = [".json", "JSON.parse(", "await ", ".then(", "useState", ">("];

fn considered(relative: &str) -> bool {
    let rooted = format!("/{relative}");
    has_extension(relative, &EXTENSIONS) && !SUPPORT.iter().any(|sign| rooted.contains(sign))
}

/// Whether something uses the member as what its type says it is.
fn needed(file: &File, read: &Read, lost: &Lost) -> bool {
    if read.raw.all_revived || read.raw.revived.contains(&lost.kind) {
        return false;
    }
    let trail = Trail::default();
    let flow = Flow::new(file, &trail, lost.kind, read.raw.copied);
    let path = &lost.path;
    let written = read.held.is_some_and(|symbol| {
        let before = Trail::default();
        Flow::new(file, &before, lost.kind, read.raw.copied).binding(symbol, path) == Use::Written
    });
    if written {
        return false;
    }
    let used = match &read.start {
        Start::Node(id) => flow.node(*id, path),
        Start::Pattern(pattern) => flow.pattern(pattern, path),
        Start::Binding(symbol) => flow.binding(*symbol, path),
        Start::Result(function) => flow.result(*function, path),
        Start::Argument(id, call, at) => flow.argument(*id, call, *at, path),
        Start::Prop(component, prop) => {
            let mut longer = vec![prop.to_string()];
            longer.extend_from_slice(path);
            flow.named_function(component, 0, &longer, None)
        }
        Start::Gone => flow.gone(),
        Start::Nowhere => Use::Silent,
    };
    used == Use::Needed
}

fn rows(parsed: &ParsedFile) -> BTreeMap<u32, Told> {
    let mut rows = BTreeMap::new();
    let file = File::of(Module::of(parsed));
    for read in reads::all(&file) {
        let needed = read.lost.iter().filter(|lost| needed(&file, &read, lost));
        let left: Vec<Lost> = needed
            .map(|lost| Lost {
                path: lost.path.iter().skip(read.around).cloned().collect(),
                kind: lost.kind,
            })
            .collect();
        if left.is_empty() {
            continue;
        }
        let copied = read.raw.copied && !read.flattened;
        rows.entry(read.at.start).or_insert_with(|| Told {
            message: message::message(&read.written, &left, copied),
            data: Map::from_iter([("subject".to_string(), json!(message::subject(&file, read.node)))]),
        });
    }
    rows
}

/// What any file of the project does to the clients that others use.
fn note_clients(args: &[String]) {
    reads::clients::forget();
    let ListedProject { project, names, .. } =
        ListedProject::read(COMMAND, args, |name| considered(name) && !is_test(name));
    for name in names {
        let path = project.join(&name);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        if ["interceptors", "defaults.", "Interceptor"]
            .iter()
            .any(|sign| text.contains(sign))
        {
            with_path(&path, reads::clients::note);
        }
    }
}

pub fn run(args: &[String]) {
    note_clients(args);
    let concerned = |text: &str| SIGNS.iter().any(|sign| text.contains(sign));
    each_file(
        COMMAND,
        args,
        Check {
            considered,
            concerned,
            found: |parsed| Some(rows(parsed)),
        },
    );
}
