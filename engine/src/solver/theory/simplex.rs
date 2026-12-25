//! The simplex method over bounded sums, with strict bounds kept as an infinitely small step.
use super::{Constraint, Relation};
use crate::solver::Budget;
use crate::solver::numbers::Rational;
use crate::solver::numbers::delta::Delta;

struct Tableau {
    rows: Vec<Vec<Rational>>,
    basic: Vec<usize>,
    row_of: Vec<Option<usize>>,
    values: Vec<Delta>,
    lower: Vec<Option<Delta>>,
    upper: Vec<Option<Delta>>,
}

fn tableau(variables: usize, constraints: &[Constraint]) -> Tableau {
    let total = variables + constraints.len();
    let mut rows = Vec::new();
    let mut lower = vec![None; total];
    let mut upper = vec![None; total];
    for (index, constraint) in constraints.iter().enumerate() {
        let mut row = vec![Rational::zero(); total];
        for (variable, weight) in &constraint.form.terms {
            row[*variable] = weight.clone();
        }
        rows.push(row);
        let limit = constraint.form.constant.neg();
        upper[variables + index] = Some(if constraint.relation == Relation::Below {
            Delta::just_below(limit.clone())
        } else {
            Delta::exact(limit.clone())
        });
        if constraint.relation == Relation::Equal {
            lower[variables + index] = Some(Delta::exact(limit));
        }
    }
    let basic: Vec<usize> = (variables..total).collect();
    let row_of = (0..total).map(|variable| variable.checked_sub(variables)).collect();
    Tableau {
        rows,
        basic,
        row_of,
        values: vec![Delta::zero(); total],
        lower,
        upper,
    }
}

impl Tableau {
    fn below_lower(&self, variable: usize) -> bool {
        self.lower[variable]
            .as_ref()
            .is_some_and(|bound| self.values[variable] < *bound)
    }

    fn above_upper(&self, variable: usize) -> bool {
        self.upper[variable]
            .as_ref()
            .is_some_and(|bound| self.values[variable] > *bound)
    }

    fn can_rise(&self, variable: usize) -> bool {
        self.upper[variable]
            .as_ref()
            .is_none_or(|bound| self.values[variable] < *bound)
    }

    fn can_fall(&self, variable: usize) -> bool {
        self.lower[variable]
            .as_ref()
            .is_none_or(|bound| self.values[variable] > *bound)
    }

    fn broken(&self) -> Option<usize> {
        (0..self.values.len()).find(|variable| {
            self.row_of[*variable].is_some() && (self.below_lower(*variable) || self.above_upper(*variable))
        })
    }

    fn entering(&self, row: usize, rising: bool) -> Option<usize> {
        (0..self.values.len()).find(|variable| {
            let weight = &self.rows[row][*variable];
            self.row_of[*variable].is_none()
                && ((weight.is_positive()
                    && if rising {
                        self.can_rise(*variable)
                    } else {
                        self.can_fall(*variable)
                    })
                    || (weight.is_negative()
                        && if rising {
                            self.can_fall(*variable)
                        } else {
                            self.can_rise(*variable)
                        }))
        })
    }

    fn pivot(&mut self, leaving: usize, entering: usize, target: Delta) {
        let row = self.row_of[leaving].expect("the leaving variable is basic");
        let weight = self.rows[row][entering].clone();
        let change = target.sub(&self.values[leaving]).scale(&Rational::one().div(&weight));
        self.values[leaving] = target;
        self.values[entering] = self.values[entering].add(&change);
        for other in 0..self.rows.len() {
            if other != row && !self.rows[other][entering].is_zero() {
                let moved = change.scale(&self.rows[other][entering]);
                self.values[self.basic[other]] = self.values[self.basic[other]].add(&moved);
            }
        }
        let inverse = Rational::one().div(&weight);
        let mut solved: Vec<Rational> = self.rows[row].iter().map(|entry| entry.mul(&inverse).neg()).collect();
        solved[entering] = Rational::zero();
        solved[leaving] = inverse;
        for other in 0..self.rows.len() {
            let factor = self.rows[other][entering].clone();
            if other == row || factor.is_zero() {
                continue;
            }
            self.rows[other][entering] = Rational::zero();
            for (column, entry) in solved.iter().enumerate() {
                if !entry.is_zero() {
                    self.rows[other][column] = self.rows[other][column].add(&factor.mul(entry));
                }
            }
        }
        self.rows[row] = solved;
        self.basic[row] = entering;
        self.row_of[leaving] = None;
        self.row_of[entering] = Some(row);
    }

    fn step(&self) -> Rational {
        let mut step = Rational::one();
        for variable in 0..self.values.len() {
            if let Some(bound) = &self.lower[variable] {
                step = bound.step_limit(&self.values[variable], step);
            }
            if let Some(bound) = &self.upper[variable] {
                step = self.values[variable].step_limit(bound, step);
            }
        }
        step
    }
}

/// Numbers that meet the constraints (`Some(Some)`), proof that none do (`Some(None)`), or nothing when the budget ran out.
pub fn model_of(variables: usize, constraints: &[Constraint], budget: &mut Budget) -> Option<Option<Vec<Rational>>> {
    if constraints
        .iter()
        .any(|constraint| constraint.form.terms.is_empty() && !constraint.holds_for_constant())
    {
        return Some(None);
    }
    let cells = constraints.len().saturating_mul(variables + constraints.len());
    budget.work.charge(cells);
    if budget.work.is_spent() {
        return None;
    }
    let mut state = tableau(variables, constraints);
    while let Some(leaving) = state.broken() {
        budget.work.charge(cells);
        if !budget.spend() {
            return None;
        }
        let rising = state.below_lower(leaving);
        let row = state.row_of[leaving].expect("a broken variable is basic");
        let Some(entering) = state.entering(row, rising) else {
            return Some(None);
        };
        let bound = if rising {
            &state.lower[leaving]
        } else {
            &state.upper[leaving]
        };
        let target = bound.clone().expect("a broken bound exists");
        state.pivot(leaving, entering, target);
    }
    let step = state.step();
    Some(Some(
        state.values[..variables]
            .iter()
            .map(|value| value.at_step(&step))
            .collect(),
    ))
}
