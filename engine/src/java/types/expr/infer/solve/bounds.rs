//! Inference variables, their bounds, and the reduction of type constraints to bounds (JLS 18.2, 18.3).
use crate::java::types::model::{OBJECT, Type};
use crate::java::types::scope::Resolver;

/// Past this many bounds the question is given up.
const LIMIT: usize = 600;

#[derive(Default)]
pub struct Variable {
    pub equal: Vec<Type>,
    pub lower: Vec<Type>,
    pub upper: Vec<Type>,
    pub found: Option<Type>,
    /// The generic class that is its declared bound, when the index does not keep the written type arguments.
    pub vague: Option<String>,
}

#[derive(Default)]
pub struct Bounds {
    pub variables: Vec<Variable>,
    count: usize,
    /// How many raw values went where type arguments are wanted.
    pub unchecked: usize,
    /// Something could not be modelled, so no answer is given.
    pub unsure: bool,
}

#[derive(Clone, Copy)]
pub enum Side {
    Equal,
    Lower,
    Upper,
}

/// The place of an inference variable among the variables.
pub fn inference(kind: &Type) -> Option<usize> {
    match kind {
        Type::Variable(name) => name.strip_prefix('#')?.parse().ok(),
        _ => None,
    }
}

pub fn proper(kind: &Type) -> bool {
    !kind.contains(&|part| inference(part).is_some())
}

impl Bounds {
    pub fn fresh(&mut self) -> Type {
        self.variables.push(Variable::default());
        Type::Variable(format!("#{}", self.variables.len() - 1))
    }

    /// The type with the variables found so far put in.
    pub fn applied(&self, kind: &Type) -> Type {
        match kind {
            Type::Variable(_) => inference(kind)
                .and_then(|at| self.variables[at].found.clone())
                .unwrap_or_else(|| kind.clone()),
            Type::Class(name, given) => {
                Type::Class(name.clone(), given.iter().map(|part| self.applied(part)).collect())
            }
            Type::Array(element) => Type::Array(Box::new(self.applied(element))),
            Type::Bounded(lower, bound) => Type::Bounded(*lower, Box::new(self.applied(bound))),
            other => other.clone(),
        }
    }
}

impl Resolver<'_> {
    /// Adds a bound and everything that follows from it and the bounds there are.
    pub(super) fn add_bound(&self, bounds: &mut Bounds, at: usize, side: Side, kind: Type) {
        let variable = &mut bounds.variables[at];
        let list = match side {
            Side::Equal => &mut variable.equal,
            Side::Lower => &mut variable.lower,
            Side::Upper => &mut variable.upper,
        };
        if list.contains(&kind) || inference(&kind) == Some(at) {
            return;
        }
        list.push(kind.clone());
        bounds.count += 1;
        if bounds.count > LIMIT {
            bounds.unsure = true;
            return;
        }
        let equal = variable.equal.clone();
        let lower = variable.lower.clone();
        let upper = variable.upper.clone();
        match side {
            Side::Equal => {
                equal.iter().for_each(|other| self.same(bounds, &kind, other));
                lower.iter().for_each(|low| self.below(bounds, low, &kind));
                upper.iter().for_each(|high| self.below(bounds, &kind, high));
            }
            Side::Lower => {
                equal.iter().for_each(|other| self.below(bounds, &kind, other));
                upper.iter().for_each(|high| self.below(bounds, &kind, high));
            }
            Side::Upper => {
                equal.iter().for_each(|other| self.below(bounds, other, &kind));
                lower.iter().for_each(|low| self.below(bounds, low, &kind));
                upper.iter().for_each(|high| self.agree(bounds, &kind, high));
            }
        }
    }

    /// Two upper bounds of one class with type arguments have the same arguments.
    fn agree(&self, bounds: &mut Bounds, one: &Type, other: &Type) {
        if let (Type::Class(first, left), Type::Class(second, right)) = (one, other)
            && first == second
            && left.len() == right.len()
        {
            for (a, b) in left.iter().zip(right) {
                if !a.is_wildcard() && !b.is_wildcard() {
                    self.same(bounds, a, b);
                }
            }
        }
    }

    /// `⟨one = other⟩`
    pub(super) fn same(&self, bounds: &mut Bounds, one: &Type, other: &Type) {
        if one == other || bounds.unsure {
            return;
        }
        if let Some(at) = inference(one) {
            self.add_bound(bounds, at, Side::Equal, other.clone());
            if let Some(also) = inference(other) {
                self.add_bound(bounds, also, Side::Equal, one.clone());
            }
        } else if let Some(at) = inference(other) {
            self.add_bound(bounds, at, Side::Equal, one.clone());
        } else {
            match (one, other) {
                (Type::Class(first, left), Type::Class(second, right))
                    if first == second && left.len() == right.len() =>
                {
                    left.iter().zip(right).for_each(|(a, b)| self.same(bounds, a, b));
                }
                (Type::Array(a), Type::Array(b)) => self.same(bounds, a, b),
                (Type::Bounded(first, a), Type::Bounded(second, b)) if first == second => self.same(bounds, a, b),
                _ => bounds.unsure |= !(super::bounds::proper(one) && super::bounds::proper(other)),
            }
        }
    }

    /// `⟨from → to⟩` and `⟨from <: to⟩`, with boxing at the top. An unchecked conversion adds no bound.
    pub(super) fn below(&self, bounds: &mut Bounds, from: &Type, to: &Type) {
        if from == to || bounds.unsure || matches!(from, Type::Null) {
            return;
        }
        if let Some(at) = inference(to) {
            let from = from.clone().boxed();
            self.add_bound(bounds, at, Side::Lower, from.clone());
            if let Some(also) = inference(&from) {
                self.add_bound(bounds, also, Side::Upper, to.clone());
            }
            return;
        }
        if let Some(at) = inference(from) {
            self.add_bound(bounds, at, Side::Upper, to.clone().boxed());
            return;
        }
        if proper(from) && proper(to) {
            return;
        }
        match (from, to) {
            (Type::Primitive(_), _) => self.below(bounds, &from.clone().boxed(), to),
            (Type::Bounded(false, bound), _) => self.below(bounds, bound, to),
            (Type::Array(a), Type::Array(b)) => self.below(bounds, a, b),
            (Type::Class(name, given), Type::Class(wanted, parts)) if !parts.is_empty() => {
                if wanted == OBJECT {
                    return;
                }
                if !self.index.is_subtype(name, wanted) {
                    bounds.unsure = true;
                    return;
                }
                let seen = if name == wanted {
                    given.clone()
                } else {
                    self.index.declared_arguments_as(from, wanted).unwrap_or_default()
                };
                // A raw value: javac converts it unchecked.
                if seen.len() != parts.len() {
                    bounds.unchecked += 1;
                    return;
                }
                parts
                    .iter()
                    .zip(&seen)
                    .for_each(|(part, argument)| self.contained(bounds, argument, part));
            }
            _ => bounds.unsure = true,
        }
    }

    /// `⟨argument <= part⟩`
    fn contained(&self, bounds: &mut Bounds, argument: &Type, part: &Type) {
        let object = Type::class(OBJECT);
        match part {
            Type::Wildcard => {}
            Type::Bounded(false, high) => match argument {
                Type::Wildcard | Type::Bounded(true, _) => self.below(bounds, &object, high),
                Type::Bounded(false, own) => self.below(bounds, own, high),
                _ => self.below(bounds, argument, high),
            },
            Type::Bounded(true, low) => match argument {
                Type::Bounded(true, own) => self.below(bounds, low, own),
                Type::Wildcard | Type::Bounded(..) => bounds.unsure = true,
                _ => self.below(bounds, low, argument),
            },
            _ => self.same(bounds, argument, part),
        }
    }
}
