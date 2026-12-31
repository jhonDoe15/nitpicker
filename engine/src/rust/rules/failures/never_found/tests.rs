use super::NotFoundNeverReturned;
use crate::engine::FileRule;
use crate::rust::rules::failures::cases::{check, check_silent};

fn rule() -> Box<dyn FileRule> {
    Box::new(NotFoundNeverReturned::default())
}

#[test]
fn a_not_found_answer_that_execute_cannot_reach_is_reported() {
    check(rule, "never-found-reported", include_str!("cases/reported.txt"));
}

#[test]
fn an_answer_that_can_be_given_is_left_alone() {
    check_silent(rule, "never-found-silent", include_str!("cases/silent.txt"));
}
