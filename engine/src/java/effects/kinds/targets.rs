//! Where the summary of a method a call names comes from: the body the call resolves to, or the bodies of the
//! implementations of an abstract method. It depends only on the classes of the view, so it is worked out once per
//! method, where the rounds of the summaries ask for it again each round.
mod settled;

use super::imports::Exported;
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::{self, Program};
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

/// A method body: its key, and the analysis of the module that compiled its class when the summary comes from
/// there.
pub struct Body {
    pub key: String,
    pub home: Option<Arc<Exported>>,
}

impl Body {
    fn of(program: &Program, declaring: &Loaded, name: &str, desc: &str) -> Body {
        let home = program.index.imported(&declaring.class.name).cloned();
        Body {
            key: program::key(&declaring.class.name, name, desc),
            home,
        }
    }
}

/// What a lambda or method reference that implements an interface runs.
pub enum Function {
    Body(Body),
    /// A method no project class declares, as the call the reference to it stands for.
    Library(Call),
}

pub enum Target {
    /// No project class declares the method.
    Missing,
    /// The method body the call runs.
    Body(Body),
    /// For each implementation of the abstract method, in the index's order, its body if it has one, and the
    /// lambdas and method references that implement it too.
    Implementations(Vec<Option<Body>>, Vec<Function>),
}

#[derive(Default)]
pub struct Targets(RefCell<FxHashMap<String, Rc<Target>>>);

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
        return Target::Body(Body::of(program, &declaring, name, desc));
    }
    let body = |implementation: &str| {
        let body = program.declaration(implementation, name, desc);
        let body = body.filter(|(concrete, method)| !program::is_abstract(concrete.method(*method)));
        body.map(|(concrete, _)| Body::of(program, &concrete, name, desc))
    };
    let implementations = program.index.implementations(&declaring.class.name);
    let bodies: Vec<Option<Body>> = implementations.iter().map(|class| body(&class.class.name)).collect();
    let made = if bodies.is_empty() {
        Vec::new()
    } else {
        functions(program, &declaring.class.name, name, desc)
    };
    Target::Implementations(bodies, made)
}

/// What the lambdas and method references of the view that implement the method run. One that may hand the work on to
/// code this view does not know is left out (`settled`): a lambda around another object of the interface says nothing
/// about what that object does.
fn functions(program: &Program, interface: &str, name: &str, desc: &str) -> Vec<Function> {
    let mut found = Vec::new();
    for made in program.functions().get(name).into_iter().flatten() {
        let arguments = descriptor::argument_count(&made.desc) == descriptor::argument_count(desc);
        let implements = arguments && program.index.is_subtype(&made.interface, interface);
        if !implements || !settled::settled(program, &made.runs) {
            continue;
        }
        let runs = &made.runs;
        let declared = program.declaration(&runs.owner, &runs.name, &runs.desc);
        let body = declared.filter(|(class, method)| !program::is_abstract(class.method(*method)));
        found.push(if let Some((class, _)) = body {
            Function::Body(Body::of(program, &class, &runs.name, &runs.desc))
        } else {
            let flow = program.flow(&made.class, made.method);
            Function::Library(Call {
                flow,
                index: made.index,
                target: runs.clone(),
            })
        });
    }
    found
}

/// `kinds/Call.java`: a call site, or the node that makes a method reference, and the method it names.
pub struct Call {
    pub flow: Rc<MethodFlow>,
    pub index: usize,
    pub target: Arc<Member>,
}
