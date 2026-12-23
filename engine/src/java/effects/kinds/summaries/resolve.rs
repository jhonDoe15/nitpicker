//! What a call resolves to while the rounds run: the live summary of a method with a body, the summary another
//! module worked out, or what all implementations of an abstract method share.
use super::{Sum, Summaries};
use crate::java::effects::kinds::imports::Which;
use crate::java::effects::starts;
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::targets::{Body, Target};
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

impl Summaries {
    pub(super) fn resolve(&self, program: &Program, key: &str, owner: &str, name: &str, desc: &str) -> Known {
        let sum_of = |body: &Body| match &body.home {
            Some(_) => Known::Fixed(self.shown(self.import(body))),
            None => self.sums.borrow().get(&body.key).cloned().map_or_else(|| Known::Fixed(Rc::default()), Known::Live),
        };
        match &*self.targets.get(program, key, owner, name, desc) {
            Target::Missing => Known::Fixed(Rc::default()),
            Target::Body(body) => sum_of(body),
            Target::Implementations(bodies) if self.which == Which::Starts => {
                let sum = |body: &Option<Body>| body.as_ref().map(|body| sum_of(body).sum()).unwrap_or_default();
                Known::Fixed(Rc::new(starts::common(bodies.iter().map(sum).collect())))
            }
            Target::Implementations(bodies) => {
                let mut common: Option<Sum> = None;
                for body in bodies {
                    let sum = body.as_ref().map(|body| sum_of(body).sum()).unwrap_or_default();
                    common = Some(match common {
                        None => sum,
                        Some(mut kept) => {
                            kept.0.retain(|(kind, _)| sum.contains(kind));
                            kept
                        }
                    });
                }
                Known::Fixed(Rc::new(common.unwrap_or_default()))
            }
        }
    }

    /// The summary the module that compiled the body's class worked out.
    fn import(&self, body: &Body) -> Rc<Sum> {
        if let Some(known) = self.imports.borrow().get(&body.key) {
            return known.clone();
        }
        let sum = Rc::new(body.home.as_ref().map(|home| home.sum(self.which, &body.key)).unwrap_or_default());
        self.imports.borrow_mut().insert(body.key.clone(), sum.clone());
        sum
    }

    /// What the current round reads of another module's summary: all of it once the rounds are over.
    fn shown(&self, sum: Rc<Sum>) -> Rc<Sum> {
        let Some(depth) = self.depth.get().filter(|depth| sum.0.iter().any(|(_, path)| path.len() > *depth)) else {
            return sum;
        };
        self.held.set(true);
        Rc::new(Sum(sum.0.iter().filter(|(_, path)| path.len() <= depth).cloned().collect()))
    }
}
