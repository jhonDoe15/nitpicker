//! `session --inbox <folder>`: one process serves the units of a whole build (the Java source sets, as `java-module`
//! requests) until it is told to finish. Callers drop requests into the inbox folder and read the answers beside them
//! (`inbox`); a unit is admitted while its estimated footprint fits what is left of the memory budget, and one unit
//! always runs (`budget`). Each unit runs on a thread and a worker pool of its own, so nothing a unit's threads keep
//! reaches another unit; what units share (`Units::keep`, the class path entries for Java) is kept for the whole session
//! and what was used longest ago is dropped under pressure. `--debug build-stats=<file>` writes one line per unit (`stats`).
use crate::cli::args::{self, Args};
use crate::engine::stop;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

mod budget;
pub mod inbox;
mod stats;

/// What a unit is expected to read: the bytes of its sources and of its class path, and the class path entries it
/// names, which the session keeps while the unit waits or runs.
#[derive(Default, Clone)]
pub struct Estimate {
    pub source_bytes: u64,
    pub classpath_bytes: u64,
    pub entries: HashSet<PathBuf>,
}

/// What a served unit reports: the line its own command prints, the files it read and the time of each part.
#[derive(Default)]
pub struct Served {
    pub line: String,
    pub files: usize,
    pub parts: Vec<(String, u64)>,
}

/// A kind of unit a session serves: requests named `<id>.<suffix>` in the inbox.
pub trait Units: Sync {
    fn suffix(&self) -> &'static str;
    /// Refuses what the session's command line may not hold for this kind.
    fn check(&self) -> Result<(), String>;
    fn estimate(&self, request: &Path) -> Estimate;
    /// Serves one request; a stop or a panic becomes a failed answer, which the caller turns into a call of its own.
    fn serve(&self, request: &Path) -> Served;
    /// Keeps what units share (the class path entries) between units from now on.
    fn keep(&self);
    /// Drops what is kept and no unit in `named` needs, used longest ago first, until about `free` bytes are dropped:
    /// the count and the bytes dropped.
    fn evict(&self, named: &HashSet<PathBuf>, free: u64) -> (usize, u64);
    /// The totals of what is kept, for the counters, and as one line for stderr.
    fn store(&self) -> serde_json::Value;
    fn store_line(&self) -> String;
    /// The classes read so far by the whole process.
    fn classes_read(&self) -> u64;
}

struct Waiting {
    id: String,
    request: PathBuf,
    estimate: Estimate,
    arrived: Instant,
}

pub(super) struct Running {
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
}

type Finished = (String, Result<Served, stop::Stop>);

pub fn run(rest: &[String], units: &'static dyn Units) {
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
    units.check().unwrap_or_else(|problem| args::fail(&format!("session: {problem}")));
    std::fs::create_dir_all(&folder).unwrap_or_else(|problem| args::fail(&format!("session: cannot make {}: {problem}", folder.display())));
    let mut budget = budget::Budget::new(budget_mb.map(|mb| mb << 20));
    let mut stats = stats::Stats::open(units);
    units.keep();
    stop::contain();
    let open = inbox::Inbox::open(&folder).unwrap_or_else(|problem| args::fail(&format!("session: {problem}")));
    let (done, finished) = mpsc::channel::<Finished>();
    let (mut waiting, mut running): (Vec<Waiting>, Vec<Running>) = (Vec::new(), Vec::new());
    let (started, mut quiet_since, mut served) = (Instant::now(), Instant::now(), 0usize);
    loop {
        for (id, request) in open.take(units.suffix()) {
            let estimate = stop::family(|| units.estimate(&request)).unwrap_or_default();
            waiting.push(Waiting { id, request, estimate, arrived: Instant::now() });
        }
        let rss = budget::resident();
        for unit in &mut running {
            unit.peak_rss = unit.peak_rss.max(rss);
        }
        let mut ended = false;
        while let Ok((id, result)) = finished.try_recv() {
            let at = running.iter().position(|unit| unit.id == id).expect("a running unit");
            let unit = running.remove(at);
            budget.learn(&unit);
            open.answer(&unit.id, &unit.request, &result);
            stats.unit(&unit, &result, budget.limit());
            served += 1;
            ended = true;
        }
        if ended || (running.is_empty() && !waiting.is_empty()) {
            let named = named(&waiting, &running);
            stats.evicted(budget.relieve(units, waiting.first().map(|unit| &unit.estimate), &running, &named));
        }
        while let Some(head) = waiting.first() {
            let Some(footprint) = budget.admit(&head.estimate, &running) else { break };
            let unit = waiting.remove(0);
            let in_flight = running.len() + 1;
            for other in &mut running {
                other.alone = false;
                other.in_flight = other.in_flight.max(in_flight);
            }
            let rss = budget::resident();
            let classes = units.classes_read();
            let id = unit.id.clone();
            let request = unit.request.clone();
            if let Err(problem) = start(units, id.clone(), request.clone(), done.clone()) {
                open.answer(&id, &request, &Err::<(), _>(stop::Stop { status: args::USAGE, line: problem }));
                continue;
            }
            running.push(Running {
                id,
                request,
                estimate: unit.estimate,
                footprint,
                started: Instant::now(),
                waited: unit.arrived.elapsed(),
                start_rss: rss,
                peak_rss: rss,
                in_flight,
                alone: in_flight == 1,
                classes,
            });
        }
        if !running.is_empty() || !waiting.is_empty() {
            quiet_since = Instant::now();
        } else if open.finishing() || quiet_since.elapsed() > Duration::from_secs(idle) || !folder.is_dir() {
            break;
        }
        std::thread::sleep(Duration::from_millis(if running.is_empty() { 5 } else { 10 }));
    }
    open.close();
    for (id, request) in open.take(units.suffix()) {
        open.answer(&id, &request, &Err::<(), _>(stop::Stop { status: args::USAGE, line: "the session ended".into() }));
    }
    stats.session(served, started.elapsed());
    let peak = budget::peak().map_or_else(|| "unknown".into(), |peak| (peak >> 20).to_string());
    eprintln!("session: {served} units in {:.0} ms; {}; peak {peak} MB", started.elapsed().as_secs_f64() * 1e3, units.store_line());
}

/// The class path entries of every unit waiting or running.
fn named(waiting: &[Waiting], running: &[Running]) -> HashSet<PathBuf> {
    let waiting = waiting.iter().map(|unit| &unit.estimate);
    waiting.chain(running.iter().map(|unit| &unit.estimate)).flat_map(|estimate| estimate.entries.iter().cloned()).collect()
}

/// Serves one unit on a thread and a worker pool of its own and sends its result back.
fn start(units: &'static dyn Units, id: String, request: PathBuf, done: mpsc::Sender<Finished>) -> Result<(), String> {
    let work = move || {
        let result = stop::family(|| {
            let pool = rayon::ThreadPoolBuilder::new().stack_size(crate::engine::guard::STACK).build();
            let pool = pool.unwrap_or_else(|problem| args::fail(&format!("session: no worker threads: {problem}")));
            let served = pool.install(|| units.serve(&request));
            drop(pool);
            served
        });
        crate::release_freed_memory();
        let _ = done.send((id, result));
    };
    let spawned = std::thread::Builder::new().stack_size(crate::engine::guard::STACK).spawn(work);
    spawned.map(drop).map_err(|problem| format!("session: no unit thread: {problem}"))
}
