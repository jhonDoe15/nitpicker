//! Picking the type of each variable from its bounds (JLS 18.4).
use super::bounds::{Bounds, Side, inference, proper};
use crate::java::types::model::{OBJECT, Type};
use crate::java::types::scope::Resolver;

impl Resolver<'_> {
    /// Finds the variables `wanted` names, and those they wait for.
    pub(super) fn resolve_variables(&self, bounds: &mut Bounds, wanted: &[usize]) {
        let mut wanted: Vec<usize> = wanted.to_vec();
        loop {
            wanted.retain(|at| bounds.variables[*at].found.is_none());
            let Some(&first) = wanted.first() else { return };
            if bounds.unsure {
                return;
            }
            let at = self.next_variable(bounds, first, &wanted);
            let Some(found) = self.instance(bounds, at) else {
                bounds.unsure = true;
                return;
            };
            bounds.variables[at].found = Some(found.clone());
            self.add_bound(bounds, at, Side::Equal, found);
            self.substitute_found(bounds);
        }
    }

    /// The variable to find next: one that waits for no other one, else one with a proper equality or lower bound.
    fn next_variable(&self, bounds: &Bounds, first: usize, wanted: &[usize]) -> usize {
        let open = |at: usize| bounds.variables[at].found.is_none();
        let all = || (0..bounds.variables.len()).filter(|at| open(*at));
        let has_proper = |list: &[Type]| list.iter().any(proper);
        let reachable = self.reached(bounds, wanted);
        let pick = |test: &dyn Fn(usize) -> bool| all().find(|at| reachable.contains(at) && test(*at));
        pick(&|at| has_proper(&bounds.variables[at].equal))
            .or_else(|| {
                pick(&|at| {
                    let variable = &bounds.variables[at];
                    !variable.lower.is_empty() && variable.lower.iter().all(proper)
                })
            })
            .or_else(|| {
                pick(&|at| {
                    let variable = &bounds.variables[at];
                    let mut every = variable.equal.iter().chain(&variable.lower).chain(&variable.upper);
                    every.all(proper)
                })
            })
            .or_else(|| pick(&|at| has_proper(&bounds.variables[at].lower)))
            .unwrap_or(first)
    }

    /// The variables that `wanted` reach through their bounds.
    fn reached(&self, bounds: &Bounds, wanted: &[usize]) -> Vec<usize> {
        let mut seen = wanted.to_vec();
        let mut next = 0;
        while next < seen.len() {
            let variable = &bounds.variables[seen[next]];
            for kind in variable.equal.iter().chain(&variable.lower) {
                named(kind, &mut seen);
            }
            next += 1;
        }
        seen
    }

    fn substitute_found(&self, bounds: &mut Bounds) {
        for at in 0..bounds.variables.len() {
            for side in [Side::Equal, Side::Lower, Side::Upper] {
                let variable = &bounds.variables[at];
                let list = match side {
                    Side::Equal => &variable.equal,
                    Side::Lower => &variable.lower,
                    Side::Upper => &variable.upper,
                };
                let changed: Vec<Type> = list
                    .iter()
                    .filter(|kind| !proper(kind))
                    .map(|kind| bounds.applied(kind))
                    .filter(|kind| !list.contains(kind))
                    .collect();
                for kind in changed {
                    self.add_bound(bounds, at, side, kind);
                }
            }
        }
    }

    /// The type of a variable, unless it is a captured wildcard, which javac keeps apart from its bound.
    fn instance(&self, bounds: &Bounds, at: usize) -> Option<Type> {
        self.chosen(bounds, at).filter(|found| !found.is_wildcard())
    }

    fn chosen(&self, bounds: &Bounds, at: usize) -> Option<Type> {
        let variable = &bounds.variables[at];
        if let Some(equal) = variable.equal.iter().find(|kind| proper(kind)) {
            return Some(equal.clone());
        }
        let lower: Vec<&Type> = variable.lower.iter().filter(|kind| proper(kind)).collect();
        if !lower.is_empty() {
            return self.least_upper(&lower);
        }
        if variable.vague.is_some() {
            return None;
        }
        let upper: Vec<&Type> = variable.upper.iter().filter(|kind| proper(kind)).collect();
        self.greatest_lower(&upper)
    }

    /// `lub`, where it is one class whose type arguments all the bounds agree on.
    fn least_upper(&self, lower: &[&Type]) -> Option<Type> {
        let (first, rest) = lower.split_first()?;
        if rest.iter().all(|kind| kind == first) {
            return Some((*first).clone());
        }
        let Type::Class(name, _) = first else { return None };
        let mut common: Vec<String> = std::iter::once(name.clone())
            .chain(self.index.lineage(name).iter().cloned())
            .collect();
        common.push(OBJECT.to_string());
        common.retain(|class| {
            rest.iter()
                .all(|kind| matches!(kind, Type::Class(other, _) if self.index.is_subtype(other, class)))
        });
        let mut lowest: Vec<&String> = common
            .iter()
            .filter(|one| {
                !common
                    .iter()
                    .any(|other| other != *one && self.index.is_subtype(other, one))
            })
            .collect();
        lowest.sort();
        lowest.dedup();
        let [only] = lowest.as_slice() else { return None };
        if !self.index.generic(only) {
            return Some(Type::class(only));
        }
        let seen = |kind: &Type| match kind {
            Type::Class(own, given) if own == *only => Some(given.clone()),
            _ => self.index.declared_arguments_as(kind, only),
        };
        let given = seen(first)?;
        rest.iter()
            .all(|kind| seen(kind).as_ref() == Some(&given))
            .then(|| Type::Class((*only).clone(), given))
    }

    /// `glb`, where one bound is below all the others.
    fn greatest_lower(&self, upper: &[&Type]) -> Option<Type> {
        if upper.is_empty() {
            return Some(Type::class(OBJECT));
        }
        upper
            .iter()
            .find(|low| {
                upper.iter().all(|high| match (low, high) {
                    (Type::Class(low, _), Type::Class(high, _)) => self.index.is_subtype(low, high),
                    _ => *low == high,
                })
            })
            .map(|found| (*found).clone())
    }
}

/// Adds the variables a type names to `into`.
pub fn named(kind: &Type, into: &mut Vec<usize>) {
    if let Some(at) = inference(kind)
        && !into.contains(&at)
    {
        into.push(at);
    }
    match kind {
        Type::Class(_, given) => given.iter().for_each(|part| named(part, into)),
        Type::Array(element) | Type::Bounded(_, element) => named(element, into),
        _ => {}
    }
}
