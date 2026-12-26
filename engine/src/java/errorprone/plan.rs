//! The checks that run on a file and the kinds of nodes each reads. They depend on the selection and on whether the
//! run holds only tests, not on the file, so the last few plans are kept for the process. A build session gives each
//! request threads of its own, which would each make them again.
use super::dispatch::Dispatch;
use super::{CHECKS, Check, FILE_CHECKS, ONLY_WHEN_SELECTED, skipped_on};
use std::sync::PoisonError;
use std::sync::{Arc, Mutex};

const KEPT: usize = 4;

pub struct Plan {
    selected: Option<Vec<String>>,
    test_only: bool,
    pub checks: Vec<&'static (&'static [&'static str], Check, &'static [&'static str])>,
    pub dispatch: Dispatch,
    pub file_checks: Vec<&'static (&'static [&'static str], Check)>,
}

static PLANS: Mutex<Vec<Arc<Plan>>> = Mutex::new(Vec::new());

/// The plan used longest ago is dropped first.
pub fn of(selected: Option<&[String]>, test_only: bool) -> Arc<Plan> {
    let mut plans = PLANS.lock().unwrap_or_else(PoisonError::into_inner);
    let known = plans
        .iter()
        .position(|plan| plan.test_only == test_only && plan.selected.as_deref() == selected);
    let plan = known.map_or_else(|| Arc::new(made(selected, test_only)), |at| plans.remove(at));
    if plans.len() >= KEPT {
        plans.remove(0);
    }
    plans.push(plan.clone());
    plan
}

fn made(selected: Option<&[String]>, test_only: bool) -> Plan {
    let wanted = |names: &[&str]| {
        !names.iter().all(|name| skipped_on(test_only, name))
            && match selected {
                Some(selected) => names.iter().any(|name| selected.iter().any(|one| one == name)),
                None => !names.iter().all(|name| ONLY_WHEN_SELECTED.contains(name)),
            }
    };
    let checks: Vec<_> = CHECKS.iter().filter(|(names, ..)| wanted(names)).collect();
    let dispatch = Dispatch::of(checks.iter().map(|(.., kinds)| *kinds));
    let file_checks = FILE_CHECKS.iter().filter(|(names, _)| wanted(names)).collect();
    Plan {
        selected: selected.map(<[String]>::to_vec),
        test_only,
        checks,
        dispatch,
        file_checks,
    }
}

#[cfg(test)]
mod tests {
    use super::super::ErrorProne;
    use super::super::dispatch::TABLES;
    use super::of;
    use crate::java::test_run::run;

    #[test]
    fn a_later_run_builds_no_table_of_its_own() {
        let tables = || {
            TABLES.set(0);
            let files = [
                ("A.java", "package p; class A {}".into()),
                ("B.java", "package p; class B {}".into()),
            ];
            run("one-plan", &files, &ErrorProne);
            TABLES.get()
        };
        assert!(
            (0..20).any(|_| tables() == 0),
            "other tests may push the plan out now and then, not every time"
        );
    }

    #[test]
    fn another_selection_gets_a_plan_of_its_own() {
        let selected = ["SelfAssignment".to_string()];
        let (all, one) = (of(None, false), of(Some(&selected), false));
        assert_eq!(one.checks.len(), 1);
        assert!(one.checks[0].0.contains(&"SelfAssignment") && all.checks.len() > 100);
        assert!(of(None, true).checks.len() <= all.checks.len());
        assert!(of(Some(&[]), false).checks.is_empty());
    }
}
