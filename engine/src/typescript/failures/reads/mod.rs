//! `failed-read-as-empty`: a read whose failure becomes an empty value, and a change or a claim of success that relies
//! on that value. A helper that hands such a value on is followed to its callers.
mod drops;
mod follow;
mod harms;
mod links;
mod values;

use crate::cli::args::{Args, fail};
use crate::cli::typescript::ListedProject;
use crate::engine::report::{self, Reason};
use crate::engine::source::read_text;
use crate::stated::facts::{is_generated, is_test};
use crate::typescript::EXTENSIONS;
use crate::typescript::failures::signs::logs::Told;
use crate::typescript::resolve::{take_unread, with_side_parsed};
use crate::typescript::support::each_file::has_extension;
use crate::typescript::support::nodes::Nodes;
use drops::{Drop, Entry, Handed, Reader};
use follow::What;
use harms::{Harm, Judge};
use links::{Files, Key, Scope};
use rayon::prelude::*;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

const COMMAND: &str = "failed-read-as-empty";
/// How many helpers may stand between the read and the code that acts on it.
const MAX_HELPERS: usize = 2;
const ADVICE: &str = "Let the failure through, stop with an answer that says it failed, or return a result that \
                      tells \"none\" from \"could not load\".";
const SUPPORT: &[&str] = &[
    "e2e",
    "e2e-tests",
    "playwright",
    "cypress",
    "test-support",
    "testing",
    "__mocks__",
    "mocks",
    "fixtures",
    "stories",
    "examples",
];

fn considered(name: &str) -> bool {
    let is_support = [".d.ts", ".e2e-", ".e2e.", ".stories.", ".mock.", ".min."]
        .iter()
        .any(|sign| name.contains(sign))
        || name.split('/').any(|folder| SUPPORT.contains(&folder));
    has_extension(name, EXTENSIONS) && !is_test(name) && !is_support
}

/// The default that hides the failure, by its file and place.
type At = (String, (usize, usize));

#[derive(Default)]
struct Seen {
    found: Vec<(At, String)>,
    handed: Vec<(Key, Drop)>,
}

fn message(harm: &Harm, drop: &Drop, file: &str, line: impl Fn(u32) -> usize) -> String {
    let read = &drop.read.shown;
    let place = |start: u32| {
        if drop.file == file {
            format!("line {}", line(start))
        } else {
            format!("line {} of `{file}`", line(start))
        }
    };
    let start = format!("When `{read}` fails, this default reads as \"nothing found\"");
    let rest = match harm {
        Harm::Skipped { shown, start, relied } => {
            format!(
                ": `{shown}` on {} is skipped, and line {} goes on as if it had run",
                place(*start),
                line(*relied)
            )
        }
        Harm::Again { shown, start } => {
            format!(
                ", and `{shown}` on {} runs although there may be one already",
                place(*start)
            )
        }
        Harm::Replaced { shown, start } => {
            format!(", and `{shown}` on {} replaces what is stored with it", place(*start))
        }
    };
    format!("{start}{rest}. {ADVICE}")
}

/// What one file does with the empty values that come in at these places.
fn judged(reader: &Reader, entries: Vec<Entry>) -> Seen {
    let mut seen = Seen::default();
    let mut known = HashSet::new();
    for entry in entries {
        let at = (entry.function, entry.drop.place);
        if known.contains(&at) && entry.drop.helper.is_none() {
            continue;
        }
        let (harm, events) = Judge {
            scope: &reader.scope,
            entry: &entry,
        }
        .harm();
        let drop = &entry.drop;
        if let Some(harm) = harm {
            let line = |start: u32| reader.parsed.lines.line(start) as usize;
            known.insert(at);
            seen.found.push((
                (drop.file.clone(), drop.place),
                message(&harm, drop, reader.relative, line),
            ));
        }
        let handed = events.iter().find_map(|event| match &event.what {
            What::Returned(empty) => Some(empty.clone()),
            _ => None,
        });
        if let Some(empty) = handed {
            known.insert(at);
            seen.handed
                .push((reader.scope.key_of(entry.function), Drop { empty, ..drop.clone() }));
        }
    }
    seen
}

struct Project<'r> {
    root: &'r Path,
    /// A failure that is told at least this way may be dropped.
    accepted: Option<Told>,
    files: Files,
}

impl Project<'_> {
    fn read(&self, relative: &str, wanted: impl Fn(&str) -> bool, handed: Option<&Handed>) -> Result<Seen, Value> {
        let lost = |detail: &str| report::fact_hand_back(relative, Reason::Unparsed, Some(detail));
        if !crate::context::command::inside(relative) {
            return Err(lost("outside the project"));
        }
        let path = self.root.join(relative);
        let Some(text) = read_text(&path) else {
            return Err(lost("cannot read"));
        };
        if is_generated(&text) || !wanted(&text) {
            return Ok(Seen::default());
        }
        let seen = crate::engine::guard::file(COMMAND, relative, || {
            with_side_parsed(&path.to_string_lossy(), &text, |parsed| {
                let nodes = Nodes::of(parsed.program);
                let scope = Scope {
                    files: &self.files,
                    nodes: &nodes,
                    file: &path,
                };
                let reader = Reader {
                    scope,
                    parsed,
                    relative,
                };
                let entries = handed.map_or_else(|| reader.own(), |handed| reader.handed(handed));
                let is_accepted = |entry: &Entry| self.accepted.is_some_and(|least| entry.drop.told >= Some(least));
                let entries = entries.into_iter().filter(|entry| !is_accepted(entry)).collect();
                judged(&reader, entries)
            })
        });
        take_unread();
        seen.map_err(|why| lost(&why))?.ok_or_else(|| lost("cannot parse"))
    }
}

/// The names under which other files ask for the helpers.
struct Asked {
    names: HashSet<String>,
    files: HashSet<PathBuf>,
}

fn names_in(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !letter.is_alphanumeric() && letter != '_' && letter != '$')
        .filter(|name| !name.is_empty())
}

impl Asked {
    fn of(handed: &Handed) -> Asked {
        let (mut names, mut files) = (HashSet::new(), HashSet::new());
        for key in handed.keys() {
            names.extend(key.name.rsplit('.').next().map(str::to_string));
            files.insert(key.file.clone());
            // A default export goes by any name, but its file is always named.
            let whole = key.file.with_extension("");
            let stem = whole
                .file_name()
                .filter(|name| *name != "index")
                .or(whole.parent().and_then(Path::file_name));
            if !key.name.contains('.') {
                names.extend(
                    stem.and_then(|stem| names_in(stem.to_str()?).last())
                        .map(str::to_string),
                );
            }
        }
        Asked { names, files }
    }

    fn is_in(&self, path: &Path, text: &str) -> bool {
        self.files.contains(path) || names_in(text).any(|name| self.names.contains(name))
    }
}

/// `--accept log,report`: the least of the ways to tell a failure that are enough.
fn accepted(arguments: &mut Args) -> Option<Told> {
    let ways = arguments.value("--accept");
    let told = |way: &str| match way {
        "log" => Told::Log,
        "report" => Told::Report,
        other => fail(&format!("{COMMAND}: --accept takes log and report, not `{other}`")),
    };
    ways.split(',').map(told).min()
}

pub fn run(args: &[String]) {
    let mut least = None;
    let own = |flag: &str, arguments: &mut Args| {
        let is_own = flag == "--accept";
        if is_own {
            least = accepted(arguments);
        }
        is_own
    };
    let ListedProject { out, project, names } = ListedProject::read_with(COMMAND, args, considered, own);
    let checked = Project {
        root: &project,
        accepted: least,
        files: Files::default(),
    };
    let mut findings: BTreeMap<At, String> = BTreeMap::new();
    let mut hand_backs = Vec::new();
    let mut known: HashSet<Key> = HashSet::new();
    let hides = |text: &str| text.contains("catch") || text.contains(".then(");
    let mut read: Vec<_> = names.par_iter().map(|name| checked.read(name, hides, None)).collect();
    for round in 0..=MAX_HELPERS {
        let mut handed = Handed::new();
        for result in read {
            match result {
                Ok(seen) => {
                    for (at, message) in seen.found {
                        findings.entry(at).or_insert(message);
                    }
                    for (key, drop) in seen.handed {
                        if !known.contains(&key) {
                            handed.entry(key).or_default().push(drop);
                        }
                    }
                }
                Err(hand_back) if round == 0 => hand_backs.push(hand_back),
                Err(_) => {}
            }
        }
        if handed.is_empty() || round == MAX_HELPERS {
            break;
        }
        known.extend(handed.keys().cloned());
        let asked = Asked::of(&handed);
        let is_asked = |name: &str, text: &str| asked.is_in(&project.join(name), text);
        read = names
            .par_iter()
            .map(|name| checked.read(name, |text| is_asked(name, text), Some(&handed)))
            .collect();
    }
    let rows = findings
        .iter()
        .map(|((file, at), message)| report::finding(file, COMMAND, *at, None, message, Map::new()));
    let output = report::facts(COMMAND, hand_backs, json!({ "findings": rows.collect::<Vec<_>>() }));
    crate::cli::args::write(&out, &format!("{}\n", serde_json::to_string(&output).expect("json")));
}
