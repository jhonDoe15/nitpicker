//! Per-check cost of a run, for `--debug errorprone-profile`: the time each check spends over all files, largest first.
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Mutex;

static SPENT: Mutex<Option<HashMap<&'static str, u128>>> = Mutex::new(None);

/// Adds one file's nanoseconds per check to the run's table.
pub fn add(spent: impl IntoIterator<Item = (&'static str, u128)>) {
    let mut table = SPENT.lock().unwrap();
    for (check, nanos) in spent {
        *table.get_or_insert_with(HashMap::new).entry(check).or_default() += nanos;
    }
}

/// The table as text, the most expensive check first, and empties it; `None` when nothing was timed.
pub fn take() -> Option<String> {
    let mut rows: Vec<_> = SPENT.lock().unwrap().take()?.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let total: u128 = rows.iter().map(|row| row.1).sum();
    let mut text = format!(
        "error prone checks: {} checks, {:.0} ms of check time (CPU, all threads)\n",
        rows.len(),
        total as f64 / 1e6
    );
    for (check, nanos) in rows {
        let _ = writeln!(text, "{:>10.1} ms  {check}", nanos as f64 / 1e6);
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_costliest_check_first_and_empties_the_table() {
        add([("Cheap", 1_000_000), ("Costly", 5_000_000)]);
        add([("Cheap", 1_000_000)]);
        let text = take().expect("table");
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].contains("2 checks") && lines[0].contains("7 ms"), "{text}");
        assert!(lines[1].ends_with("Costly") && lines[2].ends_with("Cheap"), "{text}");
        assert!(take().is_none());
    }
}
