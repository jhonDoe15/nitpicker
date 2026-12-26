use super::super::Waiting;
use std::collections::HashSet;

pub(super) fn ready(unit: &Waiting, settled: &HashSet<String>) -> bool {
    unit.estimate.after.iter().all(|key| settled.contains(key))
}

pub(super) fn unblock(waiting: &mut [Waiting], settled: &mut HashSet<String>) {
    let provided: HashSet<&String> = waiting
        .iter()
        .filter_map(|unit| unit.estimate.provides.as_ref())
        .collect();
    let after = waiting.iter().flat_map(|unit| &unit.estimate.after);
    settled.extend(after.filter(|key| !provided.contains(key)).cloned());
    if waiting.iter().any(|unit| ready(unit, settled)) {
        return;
    }
    let provider = |key: &String| {
        waiting
            .iter()
            .position(|unit| unit.estimate.provides.as_ref() == Some(key))
    };
    let next = |at: usize| {
        let key = waiting[at]
            .estimate
            .after
            .iter()
            .find(|key| !settled.contains(*key))
            .expect("a blocked unit waits");
        (provider(key).expect("a waiting unit provides it"), key.clone())
    };
    let lowest = |units: &[usize]| units.iter().copied().min_by_key(|at| &waiting[*at].estimate.provides);
    let mut walk = vec![lowest(&(0..waiting.len()).collect::<Vec<_>>()).expect("a unit waits")];
    let (from, key) = loop {
        let (to, _) = next(walk[walk.len() - 1]);
        if let Some(start) = walk.iter().position(|at| *at == to) {
            let from = lowest(&walk[start..]).expect("a cycle has a unit");
            break (from, next(from).1);
        }
        walk.push(to);
    };
    waiting[from].estimate.after.retain(|other| *other != key);
}

#[cfg(test)]
mod tests {
    use super::super::super::Estimate;
    use super::*;

    fn unit(name: &str, after: &[&str]) -> Waiting {
        let after = after.iter().map(ToString::to_string).collect();
        let estimate = Estimate {
            provides: Some(name.into()),
            after,
            ..Estimate::default()
        };
        Waiting {
            kind: 0,
            id: name.into(),
            request: Default::default(),
            estimate,
            arrived: std::time::Instant::now(),
        }
    }

    fn ready_names(waiting: &[Waiting], settled: &HashSet<String>) -> Vec<String> {
        waiting
            .iter()
            .filter(|unit| ready(unit, settled))
            .map(|unit| unit.id.clone())
            .collect()
    }

    #[test]
    fn a_missing_unit_frees_only_what_waits_for_nothing_else() {
        let mut waiting = [unit("c", &["b"]), unit("b", &["x"])];
        let mut settled = HashSet::new();
        assert!(ready_names(&waiting, &settled).is_empty());
        unblock(&mut waiting, &mut settled);
        assert_eq!(ready_names(&waiting, &settled), ["b"]);
    }

    #[test]
    fn a_cycle_is_cut_at_its_lowest_unit() {
        let mut waiting = [
            unit("d", &["c"]),
            unit("c", &["a"]),
            unit("a", &["b"]),
            unit("b", &["c"]),
        ];
        let mut settled = HashSet::new();
        unblock(&mut waiting, &mut settled);
        assert_eq!(ready_names(&waiting, &settled), ["a"]);
    }
}
