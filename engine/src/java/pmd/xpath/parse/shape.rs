//! What the shape of an expression tells about its value.
use super::boxed;
use super::syntax::{Axis, Expr, Key, Sets, Test};
use std::collections::HashSet;

pub fn gives_a_flag(function: &str) -> bool {
    matches!(
        function,
        "not"
            | "exists"
            | "empty"
            | "starts-with"
            | "ends-with"
            | "contains"
            | "matches"
            | "boolean"
            | "true"
            | "false"
            | "pmd-java:typeIs"
            | "pmd-java:typeIsExactly"
            | "pmd-java:matchesSig"
            | "pmd-java:hasAnnotation"
            | "pmd-java:nodeIs"
            | "nitpicker:runsAt"
            | "nitpicker:writtenOnlyAt"
            | "nitpicker:changedOnlyAt"
            | "nitpicker:injected"
            | "nitpicker:leavesLoops"
            | "nitpicker:polling"
            | "nitpicker:inMemoryLock"
            | "nitpicker:supportClass"
            | "nitpicker:reflectedInTests"
            | "nitpicker:comparesIdentity"
            | "nitpicker:declaresBean"
            | "nitpicker:runsAsync"
    )
}

/// Whether a predicate can only be true or false, never a position.
fn yes_or_no(predicate: &Expr) -> bool {
    match predicate {
        Expr::Or(left, right) | Expr::And(left, right) => yes_or_no(left) && yes_or_no(right),
        Expr::General(..)
        | Expr::Single(..)
        | Expr::Nodes(..)
        | Expr::Quantified(..)
        | Expr::Step(..)
        | Expr::Path(..)
        | Expr::Sets(..) => true,
        Expr::Filter(base, _) => matches!(
            base.as_ref(),
            Expr::Step(..) | Expr::Path(..) | Expr::Sets(..) | Expr::Context
        ),
        Expr::Call(name, _) => gives_a_flag(name.as_ref()),
        _ => false,
    }
}

/// A step over children, or a union of such steps, turned into the same step over all descendants.
pub fn deepened(step: Expr, allowed: bool) -> Result<Expr, Expr> {
    if !allowed {
        return Err(step);
    }
    match step {
        Expr::Step(Axis::Child, test, predicates) if predicates.iter().all(yes_or_no) => {
            Ok(Expr::Step(Axis::Descendant, test, predicates))
        }
        Expr::Filter(base, predicate) if yes_or_no(&predicate) => match deepened(*base, true) {
            Ok(base) => Ok(Expr::Filter(boxed(base), predicate)),
            Err(base) => Err(Expr::Filter(boxed(base), predicate)),
        },
        Expr::Sets(Sets::Union, left, right) => match (deepened(*left, true), deepened(*right, true)) {
            (Ok(left), Ok(right)) => Ok(Expr::Sets(Sets::Union, boxed(left), boxed(right))),
            (Ok(left), Err(right)) => Err(Expr::Sets(Sets::Union, boxed(shallow(left)), boxed(right))),
            (Err(left), Ok(right)) => Err(Expr::Sets(Sets::Union, boxed(left), boxed(shallow(right)))),
            (Err(left), Err(right)) => Err(Expr::Sets(Sets::Union, boxed(left), boxed(right))),
        },
        other => Err(other),
    }
}

/// Undoes `deepened` for a part of a union whose other part could not be turned.
fn shallow(step: Expr) -> Expr {
    match step {
        Expr::Step(Axis::Descendant, test, predicates) => Expr::Step(Axis::Child, test, predicates),
        Expr::Filter(base, predicate) => Expr::Filter(boxed(shallow(*base)), predicate),
        Expr::Sets(kind, left, right) => Expr::Sets(kind, boxed(shallow(*left)), boxed(shallow(*right))),
        other => other,
    }
}

/// How often an expression reads a variable, and whether one of the reads sits where the expression around it
/// runs once per item: a predicate, the right side of a path, the body of a loop or of a function.
#[derive(Default)]
pub struct Reads {
    pub count: usize,
    pub is_looped: bool,
}

impl Reads {
    pub fn of(expr: &Expr, name: u32) -> Reads {
        let mut reads = Reads::default();
        reads.add(expr, name, false);
        reads
    }

    fn add(&mut self, expr: &Expr, name: u32, looped: bool) {
        if matches!(expr, Expr::Variable(known) if *known == name) {
            self.count += 1;
            self.is_looped |= looped;
        }
        let first_looped = match expr {
            Expr::Step(..) | Expr::Inline(_) => 0,
            Expr::Path(..) | Expr::Filter(..) | Expr::Each(..) | Expr::For(..) | Expr::Quantified(..) => 1,
            _ => usize::MAX,
        };
        for (index, part) in expr.parts().into_iter().enumerate() {
            self.add(part, name, looped || index >= first_looped);
        }
    }
}

/// Whether an expression reads nothing of the item, position or size it is evaluated at.
/// Anything not known to be free of them counts as reading them.
pub fn unfocused(expr: &Expr) -> bool {
    match expr {
        Expr::Context | Expr::Root | Expr::Step(..) | Expr::OwnLookup(_) | Expr::Lookup(_, Key::Computed(_)) => false,
        Expr::Inline(_) => true,
        Expr::Path(base, _) | Expr::Filter(base, _) | Expr::Each(base, _) => unfocused(base),
        Expr::Call(name, arguments) => {
            !arguments.is_empty()
                && !name.starts_with("pmd-java:")
                && !name.starts_with("nitpicker:")
                && arguments.iter().all(unfocused)
        }
        _ => expr.parts().into_iter().all(unfocused),
    }
}

/// Whether an expression can give more than one item, as far as its shape tells. PMD's XPath library works
/// out a `let` value at its declaration unless it can be several items, and this copies that choice;
/// when in doubt the answer is no, which keeps the value at the declaration.
pub fn several(expr: &Expr, singles: &HashSet<u32>) -> bool {
    match expr {
        Expr::Step(axis, test, _) => !matches!(
            (axis, test),
            (Axis::Parent | Axis::Own, _) | (Axis::Attribute, Test::Named(_))
        ),
        Expr::Path(base, step) => several(base, singles) || several(step, singles),
        Expr::Filter(base, predicate) => {
            let place = match predicate.as_ref() {
                Expr::Whole(_) | Expr::Real(_) | Expr::Math(..) | Expr::Negate(_) => true,
                Expr::Call(name, _) => matches!(name.as_ref(), "last" | "position" | "count"),
                _ => false,
            };
            !place && several(base, singles)
        }
        Expr::Sets(..) | Expr::For(..) | Expr::Range(..) | Expr::Each(..) => true,
        Expr::Sequence(parts) => parts.len() > 1 || parts.iter().any(|part| several(part, singles)),
        Expr::Variable(name) => !singles.contains(name),
        Expr::If(_, then, otherwise) => several(then, singles) || several(otherwise, singles),
        Expr::Let(_, _, body, _) => several(body, singles),
        _ => false,
    }
}
