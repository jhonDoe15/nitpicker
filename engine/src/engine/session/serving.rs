//! The loop of a session: takes requests in, starts the units that fit and are ready, and answers them.
use super::budget::{self, Budget};
use super::inbox::{Inbox, callers};
use super::stats::Stats;
use super::{Kinds, Running, Served, Units, Waiting, units};
use crate::cli::args;
use crate::engine::cancel::{self, Wanted};
use crate::engine::stop::{self, Stop};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

mod order;

type Finished = (PathBuf, Result<Served, stop::Stop>);

const WAITING_PATIENCE: u64 = 6;

pub struct Serving {
    kinds: Kinds,
    folder: PathBuf,
    open: Inbox,
    budget: Budget,
    stats: Stats,
    done: mpsc::Sender<Finished>,
    finished: mpsc::Receiver<Finished>,
    waiting: Vec<Waiting>,
    running: Vec<Running>,
    /// The keys other units may wait for whose units are answered.
    settled: HashSet<String>,
    checks: callers::Checks,
    started: Instant,
    quiet_since: Instant,
    served: usize,
}

impl Serving {
    pub fn new(kinds: Kinds, (budget, stats): (Budget, Stats), (folder, open): (PathBuf, Inbox)) -> Self {
        let (done, finished) = mpsc::channel::<Finished>();
        Self {
            kinds,
            folder,
            open,
            budget,
            stats,
            done,
            finished,
            waiting: Vec::new(),
            running: Vec::new(),
            settled: HashSet::new(),
            checks: callers::Checks::new(),
            started: Instant::now(),
            quiet_since: Instant::now(),
            served: 0,
        }
    }

    /// Serves units until the build says it is finished, or nothing comes for `idle` seconds.
    pub fn serve(&mut self, idle: u64) {
        loop {
            self.take_in();
            if self.checks.due() {
                self.drop_unwanted();
            }
            self.measure();
            let has_answered = self.answer_finished();
            self.relieve(has_answered);
            self.start_ready();
            if self.open.is_gone() || self.is_over(idle) {
                break;
            }
            let pause = if self.running.is_empty() { 5 } else { 10 };
            std::thread::sleep(Duration::from_millis(pause));
        }
    }

    fn suffixes(&self) -> Vec<&'static str> {
        self.kinds.iter().map(|units| units.suffix()).collect()
    }

    fn take_in(&mut self) {
        for (kind, id, request) in self.open.arrived(&self.suffixes()) {
            let estimate = stop::family(|| self.kinds[kind].estimate(&request)).unwrap_or_default();
            if let Some(key) = &estimate.provides {
                self.settled.remove(key);
            }
            self.waiting.push(Waiting {
                kind,
                id,
                request,
                estimate,
                arrived: Instant::now(),
            });
            self.quiet_since = Instant::now();
        }
    }

    /// Tells the units whose caller is gone to end, and forgets those that wait.
    fn drop_unwanted(&mut self) {
        for unit in &self.running {
            unit.wanted.ask();
        }
        let folder = &self.folder;
        for unit in self.waiting.extract_if(.., |unit| callers::gone(folder, &unit.id)) {
            let _ = std::fs::remove_file(unit.request);
            self.settled.extend(unit.estimate.provides);
        }
    }

    fn measure(&mut self) {
        if self.running.is_empty() {
            return;
        }
        let rss = budget::resident();
        for unit in &mut self.running {
            unit.peak_rss = unit.peak_rss.max(rss);
        }
    }

    /// Answers the units that ended, and tells whether there were any.
    fn answer_finished(&mut self) -> bool {
        let served = self.served;
        while let Ok((request, result)) = self.finished.try_recv() {
            let mut requests = self.running.iter().map(|unit| &unit.request);
            let at = requests.position(|known| *known == request).expect("a running unit");
            let unit = self.running.remove(at);
            self.settled.extend(unit.estimate.provides.clone());
            if unit.wanted.ended() {
                let _ = std::fs::remove_file(&unit.request);
            } else {
                self.budget.learn(&unit);
                self.open.answer(&unit.id, &unit.request, &result);
            }
            self.stats.unit(&unit, &result, self.budget.limit());
            self.served += 1;
        }
        self.served > served
    }

    /// Drops what the units share when memory is short: after an answer, or when nothing runs and a unit is ready.
    fn relieve(&mut self, has_answered: bool) {
        let head = self.waiting.iter().find(|unit| order::ready(unit, &self.settled));
        if has_answered || (!busy(&self.running) && head.is_some()) {
            let head = head.map(|unit| (unit.kind, &unit.estimate));
            let named = || named(&self.waiting, &self.running);
            let evicted = self.budget.relieve(self.kinds, head, &self.running, named);
            self.stats.evicted(evicted);
        }
    }

    /// Starts the ready units that fit in the memory budget, in the order they came.
    fn start_ready(&mut self) {
        while let Some(at) = self.waiting.iter().position(|unit| order::ready(unit, &self.settled)) {
            let next = &self.waiting[at];
            let Some(footprint) = self.budget.admit(next.kind, &next.estimate, &self.running) else {
                break;
            };
            let unit = self.waiting.remove(at);
            self.start(unit, footprint);
        }
    }

    fn start(&mut self, unit: Waiting, footprint: u64) {
        let in_flight = self.running.len() + 1;
        for other in &mut self.running {
            other.alone = false;
            other.in_flight = other.in_flight.max(in_flight);
        }
        let rss = budget::resident();
        let classes = units::classes_read(self.kinds);
        let caller = (self.folder.clone(), unit.id.clone());
        let wanted = Wanted::until(move || callers::gone(&caller.0, &caller.1));
        let channel = (wanted.clone(), self.done.clone());
        if let Err(problem) = start(self.kinds[unit.kind], unit.request.clone(), channel) {
            self.refuse(&unit.id, &unit.request, problem);
            self.settled.extend(unit.estimate.provides);
            return;
        }
        self.running.push(Running {
            kind: unit.kind,
            id: unit.id,
            request: unit.request,
            estimate: unit.estimate,
            footprint,
            started: Instant::now(),
            waited: unit.arrived.elapsed(),
            start_rss: rss,
            peak_rss: rss,
            in_flight,
            alone: in_flight == 1,
            classes,
            wanted,
        });
    }

    fn refuse(&self, id: &str, request: &Path, line: String) {
        let status = args::USAGE;
        self.open.answer(id, request, &Err::<(), _>(Stop { status, line }));
    }

    /// Whether nothing runs, waits or is still to come. Units that wait for a unit that never came are let go first.
    fn is_over(&mut self, idle: u64) -> bool {
        if busy(&self.running) {
            self.quiet_since = Instant::now();
            return false;
        }
        let patience = if self.waiting.is_empty() {
            idle
        } else {
            idle.saturating_mul(WAITING_PATIENCE)
        };
        let is_quiet = self.open.finished() || self.quiet_since.elapsed() > Duration::from_secs(patience);
        if is_quiet && self.waiting.is_empty() {
            return true;
        }
        if is_quiet && !self.waiting.iter().any(|unit| order::ready(unit, &self.settled)) {
            order::unblock(&mut self.waiting, &mut self.settled);
        }
        false
    }

    /// Runs the build phase, answers what came too late and prints the summary; false when the build phase failed.
    pub fn close(&mut self) -> bool {
        let is_well = !self.open.finishing() || finished_well(self.kinds, &self.open.plan());
        self.open.close();
        for (_, id, request) in self.open.take(&self.suffixes()) {
            self.refuse(&id, &request, "the session ended".into());
        }
        self.stats.session(self.served, self.started.elapsed());
        let peak = budget::peak().map_or_else(|| "unknown".into(), |peak| (peak >> 20).to_string());
        let stores = self.kinds.iter().map(|units| units.store_line());
        let kept: Vec<String> = stores.filter(|line| !line.is_empty()).collect();
        eprintln!(
            "session: {} units in {:.0} ms; {}; peak {peak} MB",
            self.served,
            self.started.elapsed().as_secs_f64() * 1e3,
            kept.join("; ")
        );
        if !self.running.is_empty() {
            eprintln!("session: ended with {} units still running", self.running.len());
        }
        is_well
    }
}

fn busy(running: &[Running]) -> bool {
    running.iter().any(|unit| !unit.wanted.ended())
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
    waiting
        .chain(running.iter().map(|unit| &unit.estimate))
        .flat_map(|estimate| estimate.entries.iter().cloned())
        .collect()
}

/// Serves one unit on a thread and a worker pool of its own and sends its result back.
fn start(
    units: &'static dyn Units,
    request: PathBuf,
    (wanted, done): (Arc<Wanted>, mpsc::Sender<Finished>),
) -> Result<(), String> {
    let work = move || {
        let result = stop::family(|| {
            cancel::enter(wanted.clone());
            let pool = rayon::ThreadPoolBuilder::new().stack_size(crate::engine::guard::STACK);
            let pool = pool.start_handler(move |_| cancel::enter(wanted.clone())).build();
            let pool = pool.unwrap_or_else(|problem| args::fail(&format!("session: no worker threads: {problem}")));
            let served = pool.install(|| units.serve(&request));
            drop(pool);
            served
        });
        crate::release_freed_memory();
        let _ = done.send((request, result));
    };
    let spawned = std::thread::Builder::new()
        .stack_size(crate::engine::guard::STACK)
        .spawn(work);
    spawned
        .map(drop)
        .map_err(|problem| format!("session: no unit thread: {problem}"))
}
