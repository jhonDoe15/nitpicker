//! `--debug rule-times`: how long each rule took over all files, for finding the ones worth making faster.
use super::{Rule, known};
use crate::engine::settings;
use rustc_hash::FxHashMap;
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

static IS_ON: LazyLock<bool> = LazyLock::new(|| settings::debugging("rule-times"));
static TIMES: Mutex<FxHashMap<usize, (Duration, usize)>> =
    Mutex::new(FxHashMap::with_hasher(rustc_hash::FxBuildHasher));

pub fn timed(rule: Rule, run: impl FnOnce()) {
    if !*IS_ON {
        return run();
    }
    let started = Instant::now();
    run();
    let mut times = TIMES.lock().unwrap_or_else(PoisonError::into_inner);
    let (time, files) = times.entry(rule as usize).or_default();
    *time += started.elapsed();
    *files += 1;
}

/// Writes the times to stderr: milliseconds, files and the first name of the rule.
pub fn write() {
    let times = TIMES.lock().unwrap_or_else(PoisonError::into_inner);
    let mut rows: Vec<_> = times
        .iter()
        .map(|(rule, (time, files))| (*time, *files, *rule))
        .collect();
    rows.sort_unstable();
    for (time, files, rule) in rows.into_iter().rev() {
        let name = known()
            .find(|(_, known)| *known as usize == rule)
            .map_or("a part of a rule", |(name, _)| name);
        eprintln!("{:9.1} ms {files:6} files {name}", time.as_secs_f64() * 1e3);
    }
}
