//! The memory budget of a session. A unit's footprint is estimated from the bytes of its sources and class path,
//! scaled by what units that ran alone really added to the resident memory. A unit is admitted when the resident
//! memory, what the running units may still add and its own footprint fit the budget; one unit always runs. Under
//! pressure what the units keep and no waiting or running unit names is dropped, used longest ago first.
use super::{Estimate, Kinds, Running};
use std::collections::HashSet;
use std::path::PathBuf;

/// What any unit takes: its trees, its project and its worker threads.
const BASE: u64 = 48 << 20;
/// How many times their bytes the sources of a unit take while it runs: trees, outlines and projects.
const PER_SOURCE_BYTE: u64 = 40;
/// How much of its class path a unit decodes, as a divisor of the class path's bytes.
const CLASSPATH_SHARE: u64 = 8;

pub struct Budget {
    limit: u64,
    scales: Vec<f64>,
}

impl Budget {
    /// The budget given, else half the machine's memory, else 4 GB.
    pub fn new(given: Option<u64>, kinds: usize) -> Budget {
        let limit = given
            .or_else(|| total_memory().map(|total| total / 2))
            .unwrap_or(4 << 30)
            .max(1);
        Budget {
            limit,
            scales: vec![1.0; kinds],
        }
    }

    pub fn limit(&self) -> u64 {
        self.limit
    }

    fn footprint(&self, kind: usize, estimate: &Estimate) -> u64 {
        (raw(estimate) as f64 * self.scales[kind]) as u64
    }

    /// The footprint the waiting unit is admitted with, or `None` while it does not fit next to the running ones.
    pub fn admit(&self, kind: usize, estimate: &Estimate, running: &[Running]) -> Option<u64> {
        let footprint = self.footprint(kind, estimate);
        let parallel = std::thread::available_parallelism().map_or(1, usize::from);
        let live = running.iter().filter(|unit| !unit.wanted.ended()).count();
        let fits = live == 0 || (live < parallel && in_use(running) + footprint <= self.limit);
        fits.then_some(footprint)
    }

    /// Drops class path entries no unit named in `named` needs until the next unit (`head`) would fit, or, with
    /// nothing running, until the resident memory is inside the budget. Returns the entries and bytes dropped.
    pub fn relieve(
        &self,
        kinds: Kinds,
        head: Option<(usize, &Estimate)>,
        running: &[Running],
        named: impl FnOnce() -> HashSet<PathBuf>,
    ) -> (usize, u64) {
        let wanted = in_use(running) + head.map_or(0, |(kind, estimate)| self.footprint(kind, estimate));
        if wanted <= self.limit {
            return (0, 0);
        }
        let free = wanted - self.limit;
        let named = named();
        let dropped = kinds.iter().fold((0, 0), |(entries, bytes), units| {
            let (more, freed) = units.evict(&named, free.saturating_sub(bytes));
            (entries + more, bytes + freed)
        });
        if dropped.0 > 0 {
            crate::release_freed_memory();
        }
        dropped
    }

    /// Corrects the scale of its kind from a unit that ran alone: what it added to the resident memory against its raw
    /// estimate.
    pub fn learn(&mut self, unit: &Running) {
        let (Some(start), Some(peak)) = (unit.start_rss, unit.peak_rss) else {
            return;
        };
        if !unit.alone {
            return;
        }
        let ratio = peak.saturating_sub(start).max(BASE / 4) as f64 / raw(&unit.estimate).max(1) as f64;
        self.scales[unit.kind] = f64::midpoint(self.scales[unit.kind], ratio).clamp(0.1, 10.0);
    }
}

fn raw(estimate: &Estimate) -> u64 {
    BASE + estimate.source_bytes * PER_SOURCE_BYTE + estimate.classpath_bytes / CLASSPATH_SHARE
}

/// The resident memory, and what the running units may still add on top of what they hold now.
fn in_use(running: &[Running]) -> u64 {
    let live = || running.iter().filter(|unit| !unit.wanted.ended());
    let growing: u64 = live()
        .map(|unit| {
            unit.footprint.saturating_sub(
                unit.peak_rss
                    .zip(unit.start_rss)
                    .map_or(0, |(peak, start)| peak.saturating_sub(start)),
            )
        })
        .sum();
    match resident() {
        Some(rss) => rss + growing,
        None => live().map(|unit| unit.footprint).sum(),
    }
}

/// The process's resident memory in bytes, where the system tells it (Linux).
pub fn resident() -> Option<u64> {
    status_kb("/proc/self/status", "VmRSS:").map(|kb| kb << 10)
}

/// The most memory the process has held, in bytes, where the system tells it (Linux).
pub fn peak() -> Option<u64> {
    status_kb("/proc/self/status", "VmHWM:").map(|kb| kb << 10)
}

fn total_memory() -> Option<u64> {
    status_kb("/proc/meminfo", "MemTotal:").map(|kb| kb << 10)
}

fn status_kb(file: &str, field: &str) -> Option<u64> {
    let status = std::fs::read_to_string(file).ok()?;
    let line = status.lines().find(|line| line.starts_with(field))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn running(footprint: u64) -> Running {
        Running {
            kind: 0,
            id: "a".into(),
            request: PathBuf::new(),
            estimate: Estimate::default(),
            footprint,
            started: std::time::Instant::now(),
            waited: std::time::Duration::ZERO,
            start_rss: None,
            peak_rss: None,
            in_flight: 1,
            alone: true,
            classes: 0,
            wanted: crate::engine::cancel::Wanted::until(|| false),
        }
    }

    #[test]
    fn one_unit_always_runs_and_a_second_waits_for_room() {
        let budget = Budget {
            limit: 1,
            scales: vec![1.0],
        };
        assert!(budget.admit(0, &Estimate::default(), &[]).is_some());
        assert!(budget.admit(0, &Estimate::default(), &[running(BASE)]).is_none());
        let abandoned = Running {
            wanted: crate::engine::cancel::Wanted::until(|| true),
            ..running(BASE)
        };
        assert!(abandoned.wanted.ask());
        assert!(budget.admit(0, &Estimate::default(), &[abandoned]).is_some());
        let roomy = Budget {
            limit: u64::MAX / 4,
            scales: vec![1.0],
        };
        let parallel = std::thread::available_parallelism().map_or(1, usize::from);
        assert!(parallel < 2 || roomy.admit(0, &Estimate::default(), &[running(BASE)]).is_some());
        let left = || Running {
            wanted: crate::engine::cancel::Wanted::until(|| true),
            ..running(BASE)
        };
        let mut units: Vec<Running> = (0..parallel).map(|_| left()).collect();
        for unit in &units {
            assert!(unit.wanted.ask());
        }
        units.push(running(BASE));
        assert!(parallel < 2 || roomy.admit(0, &Estimate::default(), &units).is_some());
    }

    #[test]
    fn the_named_entries_are_only_collected_when_some_must_go() {
        let roomy = Budget {
            limit: u64::MAX / 4,
            scales: vec![1.0],
        };
        assert_eq!(roomy.relieve(&[], None, &[], || panic!("collected")), (0, 0));
        let asked = std::cell::Cell::new(false);
        let tight = Budget {
            limit: 1,
            scales: vec![1.0],
        };
        let named = || {
            asked.set(true);
            HashSet::new()
        };
        assert_eq!(tight.relieve(&[], Some((0, &Estimate::default())), &[], named), (0, 0));
        assert!(asked.get());
    }

    #[test]
    fn the_scale_follows_units_that_ran_alone() {
        let mut budget = Budget {
            limit: 1 << 40,
            scales: vec![1.0],
        };
        let mut unit = running(BASE);
        unit.start_rss = Some(100 << 20);
        unit.peak_rss = Some((100 << 20) + 3 * BASE);
        budget.learn(&unit);
        assert!((budget.scales[0] - 2.0).abs() < 1e-9, "{}", budget.scales[0]);
        unit.alone = false;
        budget.learn(&unit);
        assert!((budget.scales[0] - 2.0).abs() < 1e-9);
    }
}
