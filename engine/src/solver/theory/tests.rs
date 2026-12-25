//! The number checks on small sets of bounds.
use super::{Constraint, Found, Linear, Outcome, Problem, Relation, feasible, relaxed};
use crate::solver::numbers::Rational;
use crate::solver::{Budget, Work};
use std::collections::BTreeMap;

fn form(weights: &[(usize, i64)], constant: i64) -> Linear {
    let terms: BTreeMap<usize, Rational> = weights
        .iter()
        .map(|(unknown, weight)| (*unknown, Rational::whole(*weight)))
        .collect();
    Linear {
        terms,
        constant: Rational::whole(constant),
    }
}

fn bound(weights: &[(usize, i64)], constant: i64, relation: Relation) -> Constraint {
    Constraint {
        form: form(weights, constant),
        relation,
    }
}

fn found(whole: &[bool], constraints: Vec<Constraint>, apart: Vec<Linear>) -> Found {
    feasible(
        &Problem {
            whole,
            constraints,
            apart,
        },
        &mut Budget {
            left: 10_000,
            work: &Work::new(1_000_000),
        },
    )
}

#[test]
fn a_strict_gap_has_a_real_number_but_no_whole_one() {
    let gap = || {
        vec![
            bound(&[(0, -1)], 0, Relation::Below),
            bound(&[(0, 1)], -1, Relation::Below),
        ]
    };
    let Found::Model(model) = found(&[false], gap(), Vec::new()) else {
        panic!("a real number lies between 0 and 1")
    };
    assert!(model[0] > Rational::zero() && model[0] < Rational::one());
    assert_eq!(found(&[true], gap(), Vec::new()), Found::Nothing);
}

#[test]
fn whole_numbers_split_until_they_fit() {
    let halves = vec![
        bound(&[(0, 2), (1, -2)], -1, Relation::AtMost),
        bound(&[(0, -2), (1, 2)], 1, Relation::AtMost),
    ];
    assert_eq!(found(&[true, true], halves.clone(), Vec::new()), Found::Nothing);
    assert!(matches!(found(&[false, false], halves, Vec::new()), Found::Model(_)));
    let thirds = vec![bound(&[(0, 3)], -1, Relation::Equal)];
    assert_eq!(found(&[true], thirds, Vec::new()), Found::Nothing);
}

#[test]
fn equalities_between_whole_numbers_keep_their_parity() {
    let odd = vec![
        bound(&[(0, 1), (1, 6)], 3, Relation::Equal),
        bound(&[(0, 1), (2, -2)], 0, Relation::Equal),
    ];
    assert_eq!(found(&[true, true, true], odd, Vec::new()), Found::Nothing);
    let even = vec![
        bound(&[(0, 1), (1, 6)], 4, Relation::Equal),
        bound(&[(0, 1), (2, -2)], 0, Relation::Equal),
    ];
    let Found::Model(model) = found(&[true, true, true], even, Vec::new()) else {
        panic!("-6 * b - 4 = 2 * c has whole answers")
    };
    assert!(model.iter().all(Rational::is_integer));
    assert_eq!(model[0], model[2].mul(&Rational::whole(2)));
}

#[test]
fn values_kept_apart_fill_a_range_or_step_aside() {
    let within = |last: i64| {
        vec![
            bound(&[(0, -1)], 0, Relation::AtMost),
            bound(&[(0, 1)], -last, Relation::AtMost),
        ]
    };
    let apart = || vec![form(&[(0, 1)], 0), form(&[(0, 1)], -1)];
    assert_eq!(found(&[true], within(1), apart()), Found::Nothing);
    let Found::Model(model) = found(&[true], within(2), apart()) else {
        panic!("2 is left")
    };
    assert_eq!(model[0], Rational::whole(2));
    let unbounded = vec![form(&[(0, 1), (1, -1)], 0), form(&[(0, 1)], 0)];
    let Found::Model(free) = found(&[false, false], Vec::new(), unbounded) else {
        panic!("unbounded values step aside")
    };
    assert!(free[0] != free[1] && !free[0].is_zero());
}

#[test]
fn the_quick_check_sees_equal_values_that_must_differ() {
    let same = vec![bound(&[(0, 1), (1, -1)], 0, Relation::Equal)];
    let problem = Problem {
        whole: &[false, false],
        constraints: same,
        apart: vec![form(&[(0, 1), (1, -1)], 0)],
    };
    assert_eq!(
        relaxed(
            &problem,
            &mut Budget {
                left: 10_000,
                work: &Work::new(1_000_000)
            }
        ),
        Outcome::Unsatisfiable
    );
}

#[test]
fn numbers_are_left_unknown_when_the_work_is_spent() {
    let below = vec![
        bound(&[(0, 1), (1, 1)], 3, Relation::Equal),
        bound(&[(0, 1)], 0, Relation::Below),
        bound(&[(1, 1)], 0, Relation::Below),
    ];
    let problem = Problem {
        whole: &[true, true],
        constraints: below,
        apart: Vec::new(),
    };
    let outcomes = |limit: u64| {
        let work = Work::new(limit);
        let mut budget = Budget {
            left: 10_000,
            work: &work,
        };
        (
            relaxed(&problem, &mut budget),
            feasible(&problem, &mut budget).outcome(),
        )
    };
    assert_eq!(outcomes(1), (Outcome::Unknown, Outcome::Unknown));
    assert_eq!(outcomes(1_000_000).1, Outcome::Satisfiable);
}
