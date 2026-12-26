//! The order of the modules of a build: each after the modules it needs.
use std::sync::atomic::{AtomicUsize, Ordering};

/// Takes out of `needs` what keeps the modules from being ordered, and gives an order in which every module
/// comes after the ones it still needs. Builds do not have cycles between the main classes of their modules; when
/// the inputs show one all the same, the module with the lowest position in it stops needing the next module of
/// the cycle, and analyses the classes of that module in its own view. A module that only depends on a cycle
/// keeps what it needs.
pub fn acyclic(needs: &mut [Vec<usize>]) -> Vec<usize> {
    let mut placed = vec![false; needs.len()];
    let mut order = Vec::with_capacity(needs.len());
    while order.len() < needs.len() {
        let before = order.len();
        for at in 0..needs.len() {
            if !placed[at] && needs[at].iter().all(|home| placed[*home]) {
                placed[at] = true;
                order.push(at);
            }
        }
        if order.len() == before {
            let (from, to) = cut(needs, &placed);
            needs[from].retain(|home| *home != to);
        }
    }
    order
}

/// An edge of a cycle among the modules that are not placed: the one that leaves the lowest module of the cycle.
/// Every such module needs another one, so a walk from any of them along first needs comes back on itself.
fn cut(needs: &[Vec<usize>], placed: &[bool]) -> (usize, usize) {
    let next = |at: usize| {
        needs[at]
            .iter()
            .copied()
            .find(|home| !placed[*home])
            .expect("a stuck module needs one")
    };
    let mut walk = vec![
        (0..needs.len())
            .find(|at| !placed[*at])
            .expect("a module is not placed"),
    ];
    loop {
        let to = next(walk[walk.len() - 1]);
        if let Some(start) = walk.iter().position(|at| *at == to) {
            let lowest = *walk[start..].iter().min().expect("a cycle has a module");
            return (lowest, next(lowest));
        }
        walk.push(to);
    }
}

struct Schedule<'a, F> {
    waiting: Vec<AtomicUsize>,
    users: Vec<Vec<usize>>,
    work: &'a F,
}

impl<F: Fn(usize) + Sync> Schedule<'_, F> {
    fn start<'s>(&'s self, scope: &rayon::Scope<'s>, at: usize) {
        scope.spawn(move |scope| {
            (self.work)(at);
            for user in &self.users[at] {
                if self.waiting[*user].fetch_sub(1, Ordering::AcqRel) == 1 {
                    self.start(scope, *user);
                }
            }
        });
    }
}

/// Runs `work` for every module on the thread pool; a module starts when the modules it needs are done. `needs`
/// has no cycle and names no module twice in one list.
pub fn run<F: Fn(usize) + Sync>(needs: &[Vec<usize>], work: F) {
    let mut users = vec![Vec::new(); needs.len()];
    for (at, homes) in needs.iter().enumerate() {
        for home in homes {
            users[*home].push(at);
        }
    }
    let waiting = needs.iter().map(|homes| AtomicUsize::new(homes.len())).collect();
    let schedule = Schedule {
        waiting,
        users,
        work: &work,
    };
    rayon::scope(|scope| {
        for at in (0..needs.len()).filter(|at| needs[*at].is_empty()) {
            schedule.start(scope, at);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn a_cycle_is_cut_at_its_lowest_module() {
        let mut needs = vec![vec![1], vec![2], vec![0], vec![2]];
        let order = acyclic(&mut needs);
        assert_eq!(needs, vec![vec![], vec![2], vec![0], vec![2]]);
        assert_eq!(order, vec![0, 2, 3, 1]);
    }

    #[test]
    fn a_module_that_depends_on_a_cycle_keeps_what_it_needs() {
        let mut needs = vec![vec![1], vec![2, 3], vec![1], vec![]];
        let order = acyclic(&mut needs);
        assert_eq!(needs, vec![vec![1], vec![3], vec![1], vec![]]);
        assert_eq!(order, vec![3, 1, 2, 0]);
    }

    #[test]
    fn every_cycle_is_cut_once() {
        let mut needs = vec![vec![0, 1], vec![], vec![3], vec![2], vec![3, 2]];
        let order = acyclic(&mut needs);
        assert_eq!(needs, vec![vec![1], vec![], vec![], vec![2], vec![3, 2]]);
        assert_eq!(order, vec![1, 0, 2, 3, 4]);
    }

    #[test]
    fn every_module_runs_once_after_what_it_needs() {
        let needs = vec![vec![2, 3], vec![], vec![1], vec![1], vec![]];
        let done = Mutex::new(Vec::new());
        run(&needs, |at| done.lock().expect("lock").push(at));
        let done = done.into_inner().expect("lock");
        let place = |at: usize| done.iter().position(|other| *other == at).expect("ran");
        assert_eq!(done.len(), needs.len());
        assert!(place(1) < place(2) && place(1) < place(3) && place(2) < place(0) && place(3) < place(0));
    }
}
