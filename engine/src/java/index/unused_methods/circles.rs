const NONE: usize = usize::MAX;

pub fn uncalled_circles(callers: &[Option<Vec<usize>>]) -> Vec<Vec<usize>> {
    let mut calls = vec![Vec::new(); callers.len()];
    for (called, from) in callers.iter().enumerate() {
        for caller in from.iter().flatten() {
            calls[*caller].push(called);
        }
    }
    let is_called = called(callers, &calls);
    let callers_of = |method: usize| callers[method].as_deref().unwrap_or_default();
    let mut circle_of = vec![NONE; callers.len()];
    let mut circles: Vec<Vec<usize>> = Vec::new();
    for start in finished_last_first(callers.len(), &is_called, callers_of) {
        let mut pending = vec![start];
        while let Some(method) = pending.pop() {
            if circle_of[method] != NONE {
                continue;
            }
            if method == start {
                circles.push(Vec::new());
            }
            circle_of[method] = circles.len() - 1;
            circles[circle_of[method]].push(method);
            pending.extend(
                calls[method]
                    .iter()
                    .filter(|called| !is_called[**called] && circle_of[**called] == NONE),
            );
        }
    }
    let is_closed = |circle: &Vec<usize>| {
        circle.iter().all(|method| {
            callers_of(*method)
                .iter()
                .all(|caller| circle_of[*caller] == circle_of[*method])
        })
    };
    circles.retain(is_closed);
    for circle in &mut circles {
        circle.sort_unstable();
    }
    circles
}

fn called(callers: &[Option<Vec<usize>>], calls: &[Vec<usize>]) -> Vec<bool> {
    let mut is_called: Vec<bool> = callers.iter().map(Option::is_none).collect();
    let mut pending: Vec<usize> = (0..callers.len()).filter(|method| is_called[*method]).collect();
    while let Some(method) = pending.pop() {
        for called in &calls[method] {
            if !std::mem::replace(&mut is_called[*called], true) {
                pending.push(*called);
            }
        }
    }
    is_called
}

fn finished_last_first<'a>(count: usize, skipped: &[bool], next: impl Fn(usize) -> &'a [usize]) -> Vec<usize> {
    let mut seen = skipped.to_vec();
    let mut finished = Vec::new();
    for start in 0..count {
        finish(start, &mut seen, &next, &mut finished);
    }
    finished.reverse();
    finished
}

/// Adds the methods first reached from `start`, each after the ones it calls.
fn finish<'a>(start: usize, seen: &mut [bool], next: &impl Fn(usize) -> &'a [usize], finished: &mut Vec<usize>) {
    if std::mem::replace(&mut seen[start], true) {
        return;
    }
    let mut open = vec![(start, 0)];
    while let Some((method, at)) = open.last_mut() {
        let Some(after) = next(*method).get(*at) else {
            finished.push(*method);
            open.pop();
            continue;
        };
        *at += 1;
        if !std::mem::replace(&mut seen[*after], true) {
            open.push((*after, 0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_circles_without_a_caller_outside_are_found() {
        let callers = [
            Some(vec![]),
            Some(vec![0]),
            Some(vec![3]),
            Some(vec![2]),
            None,
            Some(vec![4, 6]),
            Some(vec![5]),
            Some(vec![7]),
            Some(vec![8, 0]),
        ];
        assert_eq!(
            uncalled_circles(&callers)
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>(),
            [vec![0], vec![2, 3], vec![7]].into()
        );
    }

    #[test]
    fn a_long_chain_and_a_dense_circle_end_quickly() {
        let started = std::time::Instant::now();
        let chain: Vec<_> = (0..100_000_usize)
            .map(|at| Some(at.checked_sub(1).into_iter().collect()))
            .collect();
        assert_eq!(uncalled_circles(&chain), [vec![0]]);
        let ring: Vec<_> = (0..1_000).map(|_| Some((0..1_000).collect())).collect();
        assert_eq!(uncalled_circles(&ring).len(), 1);
        assert!(started.elapsed().as_secs() < 5);
    }
}
