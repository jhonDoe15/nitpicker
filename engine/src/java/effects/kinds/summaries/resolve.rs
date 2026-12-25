//! What a call resolves to while the rounds run: the live summary of a method with a body, the summary another
//! module worked out, or what all implementations of an abstract method share.
use super::{Sum, Summaries};
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::kinds::imports::Which;
use crate::java::effects::kinds::targets::{Body, Function, Target};
use crate::java::effects::starts;
use std::cell::RefCell;
use std::rc::Rc;

/// What a call resolved to this round: the summary of a method with a body is seen live, as it grows.
#[derive(Clone)]
pub(super) enum Known {
    Live(Rc<RefCell<Sum>>),
    Fixed(Rc<Sum>),
}

impl Known {
    pub(super) fn sum(&self) -> Sum {
        match self {
            Known::Live(sum) => sum.borrow().clone(),
            Known::Fixed(sum) => (**sum).clone(),
        }
    }

    pub(super) fn len(&self) -> usize {
        match self {
            Known::Live(sum) => sum.borrow().0.len(),
            Known::Fixed(sum) => sum.0.len(),
        }
    }
}

/// The kinds all summaries have, with the paths of the first.
fn common(mut sums: impl Iterator<Item = Sum>) -> Sum {
    let first = sums.next().unwrap_or_default();
    sums.fold(first, |mut kept, sum| {
        kept.0.retain(|(kind, _)| sum.contains(kind));
        kept
    })
}

impl Summaries {
    pub(super) fn resolve(&self, program: &Program, key: &str, owner: &str, name: &str, desc: &str) -> Known {
        let sum = |body: &Option<Body>| body.as_ref().map(|body| self.sum_of(body).sum()).unwrap_or_default();
        match &*self.targets.get(program, key, owner, name, desc) {
            Target::Missing => Known::Fixed(Rc::default()),
            Target::Body(body) => self.sum_of(body),
            Target::Implementations(bodies, _) if self.which == Which::Starts => {
                Known::Fixed(Rc::new(starts::common(bodies.iter().map(sum).collect())))
            }
            Target::Implementations(bodies, functions) => {
                let functions = functions.iter().map(|function| match function {
                    Function::Body(body) => self.sum_of(body).sum(),
                    Function::Library(call) => (self.classifier)(program, self, call).unwrap_or_default(),
                });
                Known::Fixed(Rc::new(common(bodies.iter().map(sum).chain(functions))))
            }
        }
    }

    /// Whether a method does I/O, by itself or when a class of the view runs it: for the paging test, a lambda that
    /// stands in for a query says nothing about the loop that asks for page after page.
    pub fn may(&self, program: &Program, owner: &str, name: &str, desc: &str) -> bool {
        if self.kind(program, owner, name, desc).is_some() {
            return true;
        }
        let key = program::key(owner, name, desc);
        let target = self.targets.get(program, &key, owner, name, desc);
        let Target::Implementations(bodies, functions) = &*target else {
            return false;
        };
        let sum = |body: &Option<Body>| body.as_ref().map(|body| self.sum_of(body).sum()).unwrap_or_default();
        !functions.is_empty() && !common(bodies.iter().map(sum)).0.is_empty()
    }

    fn sum_of(&self, body: &Body) -> Known {
        match &body.home {
            Some(_) => Known::Fixed(self.shown(self.import(body))),
            None => self
                .sums
                .borrow()
                .get(&body.key)
                .cloned()
                .map_or_else(|| Known::Fixed(Rc::default()), Known::Live),
        }
    }

    /// The summary the module that compiled the body's class worked out.
    fn import(&self, body: &Body) -> Rc<Sum> {
        if let Some(known) = self.imports.borrow().get(&body.key) {
            return known.clone();
        }
        let sum = Rc::new(
            body.home
                .as_ref()
                .map(|home| home.sum(self.which, &body.key))
                .unwrap_or_default(),
        );
        self.imports.borrow_mut().insert(body.key.clone(), sum.clone());
        sum
    }

    /// What the current round reads of another module's summary: all of it once the rounds are over.
    fn shown(&self, sum: Rc<Sum>) -> Rc<Sum> {
        let Some(depth) = self
            .depth
            .get()
            .filter(|depth| sum.0.iter().any(|(_, path)| path.len() > *depth))
        else {
            return sum;
        };
        self.held.set(true);
        Rc::new(Sum(sum
            .0
            .iter()
            .filter(|(_, path)| path.len() <= depth)
            .cloned()
            .collect()))
    }
}
