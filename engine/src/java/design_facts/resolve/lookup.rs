//! The members of a type and of its supertypes.
use super::{FieldRef, MethodRef, Project};
use crate::java::design_facts::ast::text;
use std::collections::{HashSet, VecDeque};

#[derive(Clone, Copy)]
pub(crate) enum Found {
    None,
    Ambiguous,
    Method(MethodRef),
}

impl Found {
    pub(crate) fn method(self) -> Option<MethodRef> {
        match self {
            Found::Method(method) => Some(method),
            _ => None,
        }
    }
}

/// The written parameter types of a method.
pub(crate) fn signature(project: &Project, method: MethodRef) -> String {
    let params = &project.method(method).params;
    params
        .iter()
        .map(|param| param.ty.map_or_default(|ty| text::type_text(&project.ast, ty)) + ",")
        .collect()
}

impl Project<'_> {
    /// The type and its supertypes, nearest first.
    pub(crate) fn chain(&self, start: usize) -> Vec<usize> {
        let mut order = Vec::new();
        let mut queue = VecDeque::from([start]);
        let mut seen = HashSet::new();
        while let Some(current) = queue.pop_front() {
            if seen.insert(current) {
                order.push(current);
                self.link(current);
                queue.extend(self.types[current].supers.borrow().iter().copied());
            }
        }
        order
    }

    pub(crate) fn incomplete(&self, index: usize) -> bool {
        self.chain(index)
            .into_iter()
            .any(|member| self.types[member].leaves_sources.get())
    }

    pub(crate) fn field(&self, index: usize, name: &str) -> Option<FieldRef> {
        let mut chain = self.chain(index).into_iter();
        chain.find_map(|owner| self.types[owner].field(name).map(|at| FieldRef { owner, at }))
    }

    /// A field named alone inside `owner`: of the type or of a type around it.
    pub(crate) fn bare_field(&self, name: &str, owner: usize) -> Option<FieldRef> {
        let mut current = Some(owner);
        while let Some(index) = current {
            if let Some(found) = self.field(index, name) {
                return Some(found);
            }
            if self.incomplete(index) {
                return None;
            }
            current = self.types[index].outer;
        }
        None
    }

    fn members(&self, index: usize) -> impl Iterator<Item = MethodRef> + '_ {
        let chain = self.chain(index).into_iter();
        chain.flat_map(move |owner| (0..self.types[owner].methods.len()).map(move |at| MethodRef { owner, at }))
    }

    fn named(&self, method: MethodRef, name: &str) -> bool {
        let method = self.method(method);
        !method.is_constructor() && method.name == name
    }

    pub(crate) fn find_method(&self, index: usize, name: &str, count: usize) -> Found {
        let candidates = self
            .members(index)
            .filter(|method| self.named(*method, name) && self.method(*method).accepts(count));
        self.select(candidates.collect(), count)
    }

    pub(crate) fn constructor(&self, index: usize, count: usize) -> Found {
        let candidates = (0..self.types[index].methods.len()).map(|at| MethodRef { owner: index, at });
        let candidates = candidates.filter(|method| {
            let method = self.method(*method);
            method.is_constructor() && method.accepts(count)
        });
        self.select(candidates.collect(), count)
    }

    /// The methods of different signatures, the first of each.
    fn distinct(&self, methods: impl Iterator<Item = MethodRef>) -> Vec<MethodRef> {
        let mut seen = HashSet::new();
        methods.filter(|method| seen.insert(signature(self, *method))).collect()
    }

    fn select(&self, candidates: Vec<MethodRef>, count: usize) -> Found {
        if candidates.is_empty() {
            return Found::None;
        }
        let exact: Vec<MethodRef> = candidates
            .iter()
            .copied()
            .filter(|method| self.method(*method).params.len() == count)
            .collect();
        let distinct = self.distinct(if exact.is_empty() { candidates } else { exact }.into_iter());
        match distinct[..] {
            [only] => Found::Method(only),
            [first, second] => self
                .overriding(first, second)
                .or_else(|| self.overriding(second, first))
                .map_or(Found::Ambiguous, Found::Method),
            _ => Found::Ambiguous,
        }
    }

    /// `method` when it is marked `@Override` and its type is below the type of `other`.
    fn overriding(&self, method: MethodRef, other: MethodRef) -> Option<MethodRef> {
        let tree = self.method(method).tree?;
        let marked =
            self.ast.method(tree).mods.annotations.iter().any(|annotation| {
                crate::java::design_facts::facts::annotation_name(&self.ast, *annotation) == "Override"
            });
        (marked && self.chain(method.owner)[1..].contains(&other.owner)).then_some(method)
    }

    /// The one method of that name that a method reference can mean.
    pub(crate) fn only_method(
        &self,
        index: usize,
        name: &str,
        arity: Option<usize>,
        unbound: bool,
    ) -> Option<MethodRef> {
        if self.incomplete(index) {
            return None;
        }
        let fits = |method: MethodRef| {
            let method = self.method(method);
            arity.is_none_or(|arity| {
                let expected = if unbound && !method.is_static() {
                    arity.checked_sub(1)
                } else {
                    Some(arity)
                };
                expected == Some(method.params.len())
            })
        };
        let found = self
            .members(index)
            .filter(|method| self.named(*method, name) && fits(*method));
        match self.distinct(found)[..] {
            [only] => Some(only),
            _ => None,
        }
    }

    pub(crate) fn only_constructor(&self, index: usize, arity: Option<usize>) -> Option<MethodRef> {
        let found: Vec<MethodRef> = (0..self.types[index].methods.len())
            .map(|at| MethodRef { owner: index, at })
            .filter(|method| {
                let method = self.method(*method);
                method.is_constructor() && arity.is_none_or(|arity| method.params.len() == arity)
            })
            .collect();
        match found[..] {
            [only] => Some(only),
            _ => None,
        }
    }

    /// The methods of the supertypes that `method` overrides.
    pub(crate) fn overridden(&self, method: MethodRef) -> bool {
        let own = self.method(method);
        self.chain(method.owner)[1..].iter().any(|owner| {
            (0..self.types[*owner].methods.len()).any(|at| {
                let candidate = MethodRef { owner: *owner, at };
                let other = self.method(candidate);
                self.named(candidate, &own.name)
                    && !other.is_static()
                    && other.params.len() == own.params.len()
                    && self.matches_params(candidate, method)
            })
        })
    }

    fn matches_params(&self, declared: MethodRef, method: MethodRef) -> bool {
        let text =
            |ty: Option<crate::java::design_facts::ast::Id>| ty.map_or_default(|ty| text::type_text(&self.ast, ty));
        let own = self.method(declared);
        own.params
            .iter()
            .zip(&self.method(method).params)
            .all(|(param, given)| {
                let (written, given) = (text(param.ty), text(given.ty));
                let base = written.replace("[]", "");
                if own.type_vars.contains(&base) || self.types[declared.owner].type_vars.contains(&base) {
                    return written
                        .get(base.len()..)
                        .is_some_and(|dimensions| given.ends_with(dimensions));
                }
                written.rsplit('.').next() == given.rsplit('.').next()
            })
    }
}
