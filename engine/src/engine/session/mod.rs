//! `session --inbox <folder>`: one process serves the units of a whole build (the Java source sets, as `java-module`
//! requests, and the modules' effects, as `effects-module` requests) until it is told to finish. Callers drop requests into the inbox folder and read the answers beside them
//! (`inbox`); a unit is admitted while its estimated footprint fits what is left of the memory budget, and one unit
//! always runs (`budget`). A unit that waits for others is admitted once they are answered (`serving::order`). Each unit runs on a thread and a worker pool of its own, so nothing a unit's threads keep
//! reaches another unit, except the copies of the prepared XPath rules; what units share (`Units::keep`, the class path entries for Java) is kept for the whole session
//! and what was used longest ago is dropped under pressure. `--debug build-stats=<file>` writes one line per unit (`stats`).
use crate::cli::args::{self, Args};
use crate::engine::cancel::Wanted;
use crate::engine::stop;
use serving::Serving;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

mod budget;
pub mod inbox;
mod serving;
mod stats;
mod units;

pub use units::{Estimate, Kinds, Served, Units};

struct Waiting {
    kind: usize,
    id: String,
    request: PathBuf,
    estimate: Estimate,
    arrived: Instant,
}

pub(super) struct Running {
    kind: usize,
    id: String,
    request: PathBuf,
    estimate: Estimate,
    footprint: u64,
    started: Instant,
    waited: Duration,
    start_rss: Option<u64>,
    peak_rss: Option<u64>,
    in_flight: usize,
    alone: bool,
    classes: u64,
    wanted: Arc<Wanted>,
}

/// What a session opens before it serves.
struct Opened {
    folder: PathBuf,
    inbox: inbox::Inbox,
    budget: budget::Budget,
    stats: stats::Stats,
}

pub fn run(rest: &[String], kinds: Kinds) {
    let mut arguments = Args::new("session", rest);
    let (mut folder, mut budget_mb, mut idle) = (None, None, 600u64);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--inbox" => folder = Some(PathBuf::from(arguments.value("--inbox"))),
            "--memory-budget-mb" => budget_mb = Some(arguments.number::<u64>("--memory-budget-mb")),
            "--idle-seconds" => idle = arguments.number("--idle-seconds"),
            _ => arguments.unknown(&argument),
        }
    }
    let folder = arguments.required(folder, "--inbox");
    for units in kinds {
        units.check().unwrap_or_else(|problem| failed(&problem));
    }
    std::fs::create_dir_all(&folder)
        .unwrap_or_else(|problem| failed(&format!("cannot make {}: {problem}", folder.display())));
    let budget = budget::Budget::new(budget_mb.map(|mb| mb << 20), kinds.len());
    let stats = stats::Stats::open(kinds);
    for units in kinds {
        units.keep();
    }
    stop::contain();
    let inbox = inbox::Inbox::open(&folder).unwrap_or_else(|problem| failed(&problem));
    let mut serving = Serving::new(
        kinds,
        Opened {
            folder,
            inbox,
            budget,
            stats,
        },
    );
    serving.serve(idle);
    if !serving.close() {
        std::process::exit(args::USAGE);
    }
}

fn failed(problem: &str) -> ! {
    args::fail(&format!("session: {problem}"))
}
