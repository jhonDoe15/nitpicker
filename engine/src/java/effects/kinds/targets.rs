//! Where the summary of a method a call names comes from: the body the call resolves to, or the bodies of the
//! implementations of an abstract method. It depends only on the classes of the view, so it is worked out once per
//! method, where the rounds of the summaries ask for it again each round.
use crate::java::effects::flow::program::{self, Program};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub enum Target {
    /// No project class declares the method.
    Missing,
    /// The key of the method body the call runs.
    Body(String),
    /// For each implementation of the abstract method, in the index's order, the key of its body if it has one.
    Implementations(Vec<Option<String>>),
}

#[derive(Default)]
pub struct Targets(RefCell<HashMap<String, Rc<Target>>>);

impl Targets {
    pub fn get(&self, program: &Program, key: &str, owner: &str, name: &str, desc: &str) -> Rc<Target> {
        if let Some(known) = self.0.borrow().get(key) {
            return known.clone();
        }
        let found = Rc::new(find(program, owner, name, desc));
        self.0.borrow_mut().insert(key.to_string(), found.clone());
        found
    }
}

fn find(program: &Program, owner: &str, name: &str, desc: &str) -> Target {
    let Some((declaring, method)) = program.declaration(owner, name, desc) else {
        return Target::Missing;
    };
    if !program::is_abstract(declaring.method(method)) {
        return Target::Body(program::key(&declaring.class.name, name, desc));
    }
    let body = |implementation: &str| {
        let body = program.declaration(implementation, name, desc);
        let body = body.filter(|(concrete, method)| !program::is_abstract(concrete.method(*method)));
        body.map(|(concrete, _)| program::key(&concrete.class.name, name, desc))
    };
    let implementations = program.index.implementations(&declaring.class.name);
    Target::Implementations(implementations.iter().map(|implementation| body(&implementation.class.name)).collect())
}
