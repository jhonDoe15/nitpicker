//! `session --inbox <folder>`: one process serves the units of a whole build (the Java source sets, as `java-module`
//! requests, and the modules' effects, as `effects-module` requests) until it is told to finish. Callers drop requests into the inbox folder and read the answers beside them
//! (`inbox`); a unit is admitted while its estimated footprint fits what is left of the memory budget, and one unit
//! always runs (`budget`). A unit that waits for others is admitted once they are answered (`order`). Each unit runs on a thread and a worker pool of its own, so nothing a unit's threads keep
//! reaches another unit; what units share (`Units::keep`, the class path entries for Java) is kept for the whole session
//! and what was used longest ago is dropped under pressure. `--debug build-stats=<file>` writes one line per unit (`stats`).
use crate::cli::args::{self, Args};
use crate::engine::stop;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

mod budget;
pub mod inbox;
mod order;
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
}

type Finished = (PathBuf, Result<Served, stop::Stop>);

const WAITING_PATIENCE: u64 = 6;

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
    kinds.iter().for_each(|units| units.check().unwrap_or_else(|problem| args::fail(&format!("session: {problem}"))));
    std::fs::create_dir_all(&folder).unwrap_or_else(|problem| args::fail(&format!("session: cannot make {}: {problem}", folder.display())));
    let mut budget = budget::Budget::new(budget_mb.map(|mb| mb << 20), kinds.len());
    let mut stats = stats::Stats::open(kinds);
    kinds.iter().for_each(|units| units.keep());
    stop::contain();
    let open = inbox::Inbox::open(&folder).unwrap_or_else(|problem| args::fail(&format!("session: {problem}")));
    let (done, finished) = mpsc::channel::<Finished>();
    let (mut waiting, mut running): (Vec<Waiting>, Vec<Running>) = (Vec::new(), Vec::new());
    let (started, mut quiet_since, mut served) = (Instant::now(), Instant::now(), 0usize);
    let mut settled: HashSet<String> = HashSet::new();
    let suffixes: Vec<&str> = kinds.iter().map(|units| units.suffix()).collect();
    loop {
        let finishing = open.finishing();
        for (kind, id, request) in open.take(&suffixes) {
            let estimate = stop::family(|| kinds[kind].estimate(&request)).unwrap_or_default();
            if let Some(key) = &estimate.provides {
                settled.remove(key);
            }
            waiting.push(Waiting { kind, id, request, estimate, arrived: Instant::now() });
            quiet_since = Instant::now();
        }
        if !running.is_empty() {
            let rss = budget::resident();
            for unit in &mut running {
                unit.peak_rss = unit.peak_rss.max(rss);
            }
        }
        let mut ended = false;
        while let Ok((request, result)) = finished.try_recv() {
            let at = running.iter().position(|unit| unit.request == request).expect("a running unit");
            let unit = running.remove(at);
            budget.learn(&unit);
            settled.extend(unit.estimate.provides.clone());
            open.answer(&unit.id, &unit.request, &result);
            stats.unit(&unit, &result, budget.limit());
            served += 1;
            ended = true;
        }
        let head = waiting.iter().find(|unit| order::ready(unit, &settled));
        if ended || (running.is_empty() && head.is_some()) {
            let head = head.map(|unit| (unit.kind, &unit.estimate));
            stats.evicted(budget.relieve(kinds, head, &running, || named(&waiting, &running)));
        }
        while let Some(at) = waiting.iter().position(|unit| order::ready(unit, &settled)) {
            let Some(footprint) = budget.admit(waiting[at].kind, &waiting[at].estimate, &running) else { break };
            let unit = waiting.remove(at);
            let in_flight = running.len() + 1;
            for other in &mut running {
                other.alone = false;
                other.in_flight = other.in_flight.max(in_flight);
            }
            let rss = budget::resident();
            let classes = units::classes_read(kinds);
            let id = unit.id.clone();
            let request = unit.request.clone();
            if let Err(problem) = start(kinds[unit.kind], request.clone(), done.clone()) {
                open.answer(&id, &request, &Err::<(), _>(stop::Stop { status: args::USAGE, line: problem }));
                settled.extend(unit.estimate.provides);
                continue;
            }
            running.push(Running {
                kind: unit.kind,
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
        if !running.is_empty() {
            quiet_since = Instant::now();
        } else {
            let patience = if waiting.is_empty() { idle } else { idle.saturating_mul(WAITING_PATIENCE) };
            let over = finishing || quiet_since.elapsed() > Duration::from_secs(patience) || !folder.is_dir();
            if !folder.is_dir() || (over && waiting.is_empty()) {
                break;
            }
            if over && !waiting.iter().any(|unit| order::ready(unit, &settled)) {
                order::unblock(&mut waiting, &mut settled);
            }
        }
        std::thread::sleep(Duration::from_millis(if running.is_empty() { 5 } else { 10 }));
    }
    let failed = open.finishing() && !finished_well(kinds, &open.plan());
    open.close();
    for (_, id, request) in open.take(&suffixes) {
        open.answer(&id, &request, &Err::<(), _>(stop::Stop { status: args::USAGE, line: "the session ended".into() }));
    }
    stats.session(served, started.elapsed());
    let peak = budget::peak().map_or_else(|| "unknown".into(), |peak| (peak >> 20).to_string());
    let kept: Vec<String> = kinds.iter().map(|units| units.store_line()).filter(|line| !line.is_empty()).collect();
    eprintln!("session: {served} units in {:.0} ms; {}; peak {peak} MB", started.elapsed().as_secs_f64() * 1e3, kept.join("; "));
    if failed {
        std::process::exit(args::USAGE);
    }
}

/// Runs the build phase of every kind; false when one of them failed.
fn finished_well(kinds: Kinds, plan: &str) -> bool {
    let mut well = true;
    for units in kinds {
        let problem = match stop::family(|| units.finish(plan)) {
            Ok(Ok(())) => continue,
            Ok(Err(problem)) => problem,
            Err(stopped) => stopped.line,
        };
        eprintln!("session: the build phase of {} failed: {problem}", units.suffix());
        well = false;
    }
    well
}

/// The class path entries of every unit waiting or running.
fn named(waiting: &[Waiting], running: &[Running]) -> HashSet<PathBuf> {
    let waiting = waiting.iter().map(|unit| &unit.estimate);
    waiting.chain(running.iter().map(|unit| &unit.estimate)).flat_map(|estimate| estimate.entries.iter().cloned()).collect()
}

/// Serves one unit on a thread and a worker pool of its own and sends its result back.
fn start(units: &'static dyn Units, request: PathBuf, done: mpsc::Sender<Finished>) -> Result<(), String> {
    let work = move || {
        let result = stop::family(|| {
            let pool = rayon::ThreadPoolBuilder::new().stack_size(crate::engine::guard::STACK).build();
            let pool = pool.unwrap_or_else(|problem| args::fail(&format!("session: no worker threads: {problem}")));
            let served = pool.install(|| units.serve(&request));
            drop(pool);
            served
        });
        crate::release_freed_memory();
        let _ = done.send((request, result));
    };
    let spawned = std::thread::Builder::new().stack_size(crate::engine::guard::STACK).spawn(work);
    spawned.map(drop).map_err(|problem| format!("session: no unit thread: {problem}"))
}
