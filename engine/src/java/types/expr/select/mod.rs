//! The method a call picks among those with its name.
use super::{Call, Shape, boxed};
use crate::java::types::model::{ClassInfo, Method, Type};
use crate::java::types::scope::Resolver;

mod unknown;

type Candidate<'c> = (&'c ClassInfo, &'c Method);

/// The arguments of a call in one of the phases of the search: exact, with boxing, with a variable number of arguments.
#[derive(Clone, Copy)]
pub(super) struct Phase<'s> {
    pub(super) shapes: &'s [Shape],
    pub(super) number: u8,
}

/// The type of the parameter at `place`, the element type for one of variable arity.
fn parameter(method: &Method, place: usize, spread: bool) -> Option<Type> {
    let last = method.parameters.len().checked_sub(1)?;
    match method.parameters.get(place.min(last)) {
        Some(Type::Array(element)) if spread && method.varargs && place >= last => Some((**element).clone()),
        _ if place > last => None,
        found => found.cloned(),
    }
}

pub(super) fn unboxed(kind: &Type) -> Option<&'static str> {
    match kind {
        Type::Primitive(name) => Some(*name),
        Type::Class(name, _) => boxed(name),
        _ => None,
    }
}

/// Which of two parameter types fits an argument without boxing, when just one of them is primitive as it is.
fn same_boxing(argument: &Type, first: &Type, second: &Type) -> Option<bool> {
    let is_primitive = |kind: &Type| matches!(kind, Type::Primitive(_));
    let wanted = unboxed(argument)?;
    if is_primitive(argument) == is_primitive(first) || is_primitive(argument) == is_primitive(second) {
        return None;
    }
    if unboxed(first) == Some(wanted) {
        return Some(true);
    }
    (unboxed(second) == Some(wanted)).then_some(false)
}

impl Resolver<'_> {
    /// PMD's test of whether `first` is more specific than `second` for the arguments: the first argument whose formal
    /// types are subtypes decides; with boxing, a formal that is the boxed or unboxed type of a typed argument wins;
    /// otherwise each formal of `first` has to convert to the one of `second`.
    fn more_specific(&self, first: &Method, second: &Method, phase: Phase) -> bool {
        let spread = phase.number == 2;
        let pair = |place: usize| Some((parameter(first, place, spread)?, parameter(second, place, spread)?));
        for (place, shape) in phase.shapes.iter().enumerate() {
            let Some((si, ti)) = pair(place) else { return false };
            if si == ti {
                continue;
            }
            if let Some(decided) = self.more_specific_parameter((&si, &ti), shape, phase.number) {
                return decided;
            }
        }
        if spread && second.parameters.len() == phase.shapes.len() + 1 {
            return pair(phase.shapes.len()).is_some_and(|(si, ti)| self.assignable(&si, &ti, false));
        }
        true
    }

    /// Whether the first of two different parameter types is the more specific one, or nothing when the next parameter
    /// decides.
    fn more_specific_parameter(&self, (first, second): (&Type, &Type), shape: &Shape, phase: u8) -> Option<bool> {
        if self.assignable(first, second, true) {
            return Some(true);
        }
        if self.assignable(second, first, true) || matches!(shape, Shape::Function(..)) {
            return Some(false);
        }
        if let (true, Shape::Typed(argument)) = (phase > 0, shape)
            && let Some(decided) = same_boxing(argument, first, second)
        {
            return Some(decided);
        }
        (!self.assignable(first, second, phase == 0)).then_some(false)
    }

    pub(super) fn select_among(&self, owner: Type, candidates: &[Candidate], shapes: &[Shape]) -> Option<Call> {
        let candidates: Vec<(Candidate, Vec<Type>)> = candidates
            .iter()
            .filter(|(class, method)| self.visible(class, method))
            .map(|candidate| (*candidate, self.fitted_parameters(&owner, *candidate)))
            .collect();
        for number in 0..3 {
            let applicable: Vec<Candidate> = candidates
                .iter()
                .filter(|((_, method), formals)| self.applicable(method, formals, shapes, number))
                .map(|(candidate, _)| *candidate)
                .collect();
            if applicable.is_empty() {
                continue;
            }
            let (class, method) = self.most_specific(&applicable, Phase { shapes, number })?;
            return Some(Call {
                raw: false,
                receiver: owner,
                declaring: class.name.clone(),
                method: self.signed_as_declared(class, method),
            });
        }
        None
    }

    fn fitted_parameters(&self, owner: &Type, (class, method): Candidate) -> Vec<Type> {
        if !method.type_parameters.is_empty() {
            let count = method.generic_parameters.len();
            return method.parameters.iter().take(count).cloned().collect();
        }
        let map = self.member_map(owner, &class.name);
        let pairs = method.generic_parameters.iter().zip(&method.parameters);
        pairs.map(|(generic, _)| self.plain(generic.substitute(&map))).collect()
    }

    fn most_specific<'c>(&self, applicable: &[Candidate<'c>], phase: Phase) -> Option<Candidate<'c>> {
        if let [one] = applicable {
            return Some(*one);
        }
        let typed = phase.shapes.iter().map(|shape| match shape {
            Shape::Typed(kind) => Some(kind.erased()),
            _ => None,
        });
        if phase.shapes.iter().any(|shape| matches!(shape, Shape::Unknown)) {
            return None;
        }
        let typed = typed.collect::<Option<Vec<Type>>>();
        let is_exact = |(_, method): &&Candidate| typed.as_ref().is_some_and(|actual| method.parameters == *actual);
        let is_narrowest = |(_, method): &&Candidate| {
            let mut others = applicable.iter();
            others.all(|(_, other)| self.narrower(method, other, phase.shapes))
        };
        let found = applicable
            .iter()
            .find(is_exact)
            .or_else(|| applicable.iter().find(is_narrowest));
        found.copied().or_else(|| self.most_specific_spread(applicable, phase))
    }

    /// The first method of variable arity that no other one beats.
    fn most_specific_spread<'c>(&self, applicable: &[Candidate<'c>], phase: Phase) -> Option<Candidate<'c>> {
        let mut all = applicable.iter();
        if phase.number != 2 || !all.all(|(_, method)| method.varargs && !method.parameters.is_empty()) {
            return None;
        }
        self.unbeaten(applicable, phase).first().copied()
    }

    /// The candidates are added in order: one that a kept candidate beats is dropped, one that beats kept candidates
    /// drops them. PMD takes the first one left.
    pub(super) fn unbeaten<'c>(&self, applicable: &[Candidate<'c>], phase: Phase) -> Vec<Candidate<'c>> {
        let beats = |first: &Method, second: &Method| {
            self.more_specific(first, second, phase) && !self.more_specific(second, first, phase)
        };
        let mut kept: Vec<Candidate> = Vec::new();
        for candidate in applicable {
            if !kept.iter().any(|existing| beats(existing.1, candidate.1)) {
                kept.retain(|existing| !beats(candidate.1, existing.1));
                kept.push(*candidate);
            }
        }
        kept
    }

    fn narrower(&self, method: &Method, other: &Method, shapes: &[Shape]) -> bool {
        let pairs = method.parameters.iter().zip(&other.parameters);
        method.parameters.len() == other.parameters.len()
            && pairs.enumerate().all(|(at, (a, b))| {
                let is_function = matches!(shapes.get(at), Some(Shape::Function(..)));
                self.assignable(a, b, true) || is_function && self.narrower_function(a, b)
            })
    }

    /// For a lambda, the function type with a result is the more specific one, then the one with the narrower result.
    fn narrower_function(&self, a: &Type, b: &Type) -> bool {
        let function = |kind: &Type| Some(self.index.functional_method(&kind.name())?.1);
        let (Some(first), Some(second)) = (function(a), function(b)) else {
            return false;
        };
        let void = Type::Primitive("void");
        first.parameters.len() == second.parameters.len()
            && first.returns != void
            && (second.returns == void || self.assignable(&first.returns, &second.returns, true))
    }
}
