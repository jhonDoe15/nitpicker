//! The method PMD picks for a call when arguments of unknown type leave several.
use super::{Candidate, Phase};
use crate::java::types::expr::{Call, Select, Shape};
use crate::java::types::model::Type;
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

fn picked((class, method): Candidate, owner: Type) -> Call {
    Call {
        raw: false,
        receiver: owner,
        declaring: class.name.clone(),
        method: method.clone(),
    }
}

impl<'a> Resolver<'a> {
    /// `resolve_call`, and when the arguments of unknown type leave several candidates, the one PMD takes: the first
    /// of the most specific ones, which PMD keeps as a failed choice.
    pub fn resolve_call_as_pmd(&self, call: Node) -> Option<Call> {
        self.resolve_call_by(call, Self::select_as_pmd)
    }

    /// `resolve_call_as_pmd` without the failed choices.
    pub fn resolve_call_surely(&self, call: Node) -> Option<Call> {
        self.resolve_call_by(call, Self::select_surely)
    }

    fn resolve_call_by(&self, call: Node, select: Select<'a>) -> Option<Call> {
        if let Some(found) = self.resolve_call(call) {
            return Some(found);
        }
        if self.depth.get() == 0 && self.resolving.borrow().is_empty() && self.busy.borrow().is_empty() {
            self.work.set(0);
        }
        if self.spent() {
            return None;
        }
        self.in_turn(call, || self.pick_call(call, select))
    }

    fn select_as_pmd(&self, owner: Type, candidates: &[Candidate], shapes: &[Shape]) -> Option<Call> {
        self.select(owner.clone(), candidates, shapes).or_else(|| {
            let left = self.undecided(&owner, candidates, shapes);
            left.first().map(|first| picked(*first, owner))
        })
    }

    fn select_surely(&self, owner: Type, candidates: &[Candidate], shapes: &[Shape]) -> Option<Call> {
        self.select(owner.clone(), candidates, shapes).or_else(
            || match self.undecided(&owner, candidates, shapes)[..] {
                [only] => Some(picked(only, owner)),
                _ => None,
            },
        )
    }

    /// The candidates that fit arguments of which some have an unknown type, without those that another one beats.
    fn undecided<'c>(&self, owner: &Type, candidates: &[Candidate<'c>], shapes: &[Shape]) -> Vec<Candidate<'c>> {
        if !shapes.iter().any(|shape| matches!(shape, Shape::Unknown)) {
            return Vec::new();
        }
        let mut visible = self.fitting(candidates, shapes);
        visible.retain(|(class, method)| self.visible(class, method));
        let fits = |(class, method): &Candidate, phase: u8| {
            let formals: Vec<Type> = if method.type_parameters.is_empty() {
                let map = self.member_map(owner, &class.name);
                let generic = method.generic_parameters.iter();
                generic.map(|generic| generic.substitute(&map)).collect()
            } else {
                method.parameters.clone()
            };
            self.applicable(method, &formals, shapes, phase)
        };
        let left = |number: u8| {
            let applicable: Vec<Candidate> = visible.iter().copied().filter(|one| fits(one, number)).collect();
            self.unbeaten(&applicable, Phase { shapes, number })
        };
        (0..3).map(left).find(|left| !left.is_empty()).unwrap_or_default()
    }
}
