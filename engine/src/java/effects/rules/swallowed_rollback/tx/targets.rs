//! What a call can run: the methods of the project behind it, and the function objects it is handed.
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::opcodes::{INVOKESPECIAL, INVOKESTATIC};
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::Annotated;
use crate::java::effects::classes::index::{ACC_ABSTRACT, ACC_INTERFACE};
use crate::java::effects::flow::functions::Function;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::{Program, is_abstract};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

const BEANS: &str = "org/springframework/beans/factory/BeanFactory";
const ASYNC: &str = "Lorg/springframework/scheduling/annotation/Async;";
/// The proxy of such a class translates the exceptions of JPA.
pub const REPOSITORY: &str = "Lorg/springframework/stereotype/Repository;";
/// Libraries that run a function object before they return.
const RUNS: &[&str] = &["java/util/", "java/lang/Iterable", "kotlin/collections/", "kotlin/sequences/"];

/// The function interfaces of libraries that code calls itself.
const FUNCTIONS: &[&str] =
    &["java/util/function/", "java/lang/Runnable", "java/util/concurrent/Callable", "kotlin/jvm/functions/"];

/// A function object: the method it runs, and the method a reference to another object's names.
#[derive(Clone)]
pub struct Work {
    pub body: Rc<MethodFlow>,
    pub proxied: Option<Arc<Member>>,
    /// The node that makes the object.
    pub made: usize,
}

/// The function objects the call at the node takes, with the position of the parameter each goes to.
pub fn handed_over(program: &Program, flow: &Rc<MethodFlow>, at: usize) -> Vec<(usize, Work)> {
    let mut found = Vec::new();
    for made in program.lambdas(flow).iter().filter(|made| made.consumer == Some(at)) {
        let work = |body: Rc<MethodFlow>, proxied| (made.argument, Work { body, proxied, made: made.index });
        found.extend(made.bodies.iter().map(|body| work(body.clone(), None)));
        let Some(target) = &made.reference else { continue };
        let Some((owner, method)) = program.declaration(&target.owner, &target.name, &target.desc) else { continue };
        if is_abstract(owner.method(method)) {
            continue;
        }
        let this = flow.def().access & ACC_STATIC == 0
            && flow
                .operands(made.index)
                .first()
                .is_some_and(|value| Origins::new(flow).identity(Some(value)).parameters.contains(0));
        found.push(work(program.flow(&owner, method), (!this).then(|| target.clone())));
    }
    found
}

/// Whether the call is to a library that runs the function objects it takes before it returns.
pub fn runs_works(call: &Member) -> bool {
    !call.owner.starts_with("java/util/concurrent/") && RUNS.iter().any(|prefix| call.owner.starts_with(prefix))
}

/// The function objects a library runs before the call returns.
pub fn run_here(program: &Program, flow: &Rc<MethodFlow>, at: usize) -> Vec<(usize, Work)> {
    if flow.call(at).is_some_and(|call| runs_works(call)) { handed_over(program, flow, at) } else { Vec::new() }
}

pub fn is_template(program: &Program, call: &Member) -> bool {
    matches!(&*call.name, "execute" | "executeWithoutResult")
        && program.index.is_subtype(&call.owner, super::templates::OPERATIONS)
}

/// The checked exceptions a library method declares.
pub fn declared(program: &Program, call: &Member) -> Vec<Arc<str>> {
    let Some(header) = program.index.library(&call.owner) else { return Vec::new() };
    let Some(class) = header.class() else { return Vec::new() };
    let method = class.methods.iter().find(|method| method.name == call.name && method.desc == call.desc);
    let unchecked = |kind: &str| super::attributes::unchecked(&program.index, kind);
    method.map_or(Vec::new(), |method| method.exceptions.iter().filter(|kind| !unchecked(kind)).cloned().collect())
}

/// What the call at the node runs in the project.
#[derive(Clone)]
pub enum Target {
    /// Nothing the project has a body for.
    Outside,
    One(Rc<MethodFlow>),
    /// One of several bodies, and the code does not show which.
    Unclear,
}

/// The bodies a call can run in the project, however it is reached: a failure is looked for in them and what a
/// handler calls is judged by them. `functions` when a function object can stand for the method as well.
#[derive(Default)]
pub struct Found {
    pub bodies: Vec<Rc<MethodFlow>>,
    pub functions: bool,
    /// The project declares the method and has no body for it.
    pub missing: bool,
}

/// What each call finds, by whether its class can be replaced.
type Known = RefCell<HashMap<(bool, Arc<Member>), Rc<Found>>>;

/// Finds those bodies, each method once.
pub struct Bodies<'a> {
    program: &'a Program,
    known: Known,
}

impl<'a> Bodies<'a> {
    pub fn new(program: &'a Program) -> Bodies<'a> {
        Bodies { program, known: RefCell::default() }
    }

    pub fn of(&self, flow: &MethodFlow, at: usize) -> Rc<Found> {
        let Some(call) = flow.call(at) else { return Rc::default() };
        self.named(direct(flow, at), call)
    }

    /// `direct` when the class of the call cannot be replaced.
    pub fn named(&self, direct: bool, call: &Arc<Member>) -> Rc<Found> {
        let key = (direct, call.clone());
        if let Some(known) = self.known.borrow().get(&key) {
            return known.clone();
        }
        let found = Rc::new(self.find(direct, call));
        self.known.borrow_mut().insert(key, found.clone());
        found
    }

    pub fn target(&self, flow: &MethodFlow, at: usize) -> Target {
        let found = self.of(flow, at);
        match &found.bodies[..] {
            _ if found.functions => Target::Unclear,
            [] => Target::Outside,
            [one] => Target::One(one.clone()),
            _ => Target::Unclear,
        }
    }

    /// The body of a `super`, static or private call, or all there are for an interface or a method that is
    /// overridden. The body of an abstract class counts only when a class below keeps it.
    fn find(&self, direct: bool, call: &Member) -> Found {
        let program = self.program;
        let body = |owner: &str| {
            let (declaring, method) = program.declaration(owner, &call.name, &call.desc)?;
            (!is_abstract(declaring.method(method))).then(|| program.flow(&declaring, method))
        };
        let Some((declaring, method)) = program.declaration(&call.owner, &call.name, &call.desc) else {
            return Found::default();
        };
        let own = body(&call.owner);
        if direct {
            return Found { bodies: own.into_iter().collect(), ..Found::default() };
        }
        let mut bodies: Vec<Rc<MethodFlow>> = Vec::new();
        bodies.extend(own.filter(|_| declaring.class.access & (ACC_ABSTRACT | ACC_INTERFACE) == 0));
        let below = program.index.implementations(&call.owner);
        if bodies.is_empty() || !program.sealed(&call.owner, &call.name, &call.desc) {
            for class in below {
                let one = body(&class.class.name);
                bodies.extend(one.filter(|one| !bodies.iter().any(|known| known.id == one.id)));
            }
        }
        if bodies.is_empty() && below.is_empty() {
            bodies.extend(body(&call.owner));
        }
        let functions = is_abstract(declaring.method(method)) && self.functions(call).next().is_some();
        let missing = bodies.is_empty() && !functions;
        Found { bodies, functions, missing }
    }

    /// The function objects of the project that can stand for the method of the call.
    fn functions<'s>(&'s self, call: &'s Member) -> impl Iterator<Item = &'s Function> {
        let made = self.program.functions().get(&call.name).into_iter().flatten();
        made.filter(|made| self.program.index.is_subtype(&made.interface, &call.owner))
    }

    /// The bodies of the function objects that the call can run: those that callers hand to the parameter it is made
    /// on, the one the method makes itself, else all of the kind. `None` when nothing shows which function it is.
    pub fn functions_run(&self, flow: &MethodFlow, at: usize) -> Option<Vec<Rc<MethodFlow>>> {
        let call = flow.call(at)?;
        let receiver = Origins::new(flow).identity(flow.receiver(at));
        let handed = |made: &Function| {
            let maker = self.program.flow(&made.class, made.method);
            let uses = self.program.lambdas(&maker);
            let used = uses.iter().find(|used| used.index == made.index);
            used.is_some_and(|used| {
                let taker = used.consumer.and_then(|at| maker.call(at));
                taker.is_some_and(|taker| taker.name == flow.def().name && taker.desc == flow.def().desc)
                    && receiver.parameters.contains(flow.parameter_slot(used.argument))
            })
        };
        let own = |made: &Function| {
            made.class.class.name == flow.owner.class.name
                && *made.class.method(made.method).name == *flow.def().name
                && made.class.method(made.method).desc == flow.def().desc
                && receiver.terminals.contains(made.index as u32)
        };
        let all: Vec<&Function> = self.functions(call).collect();
        let mut chosen: Vec<&Function> = all.iter().copied().filter(|made| handed(made) || own(made)).collect();
        if chosen.is_empty() && receiver.parameters.is_empty() {
            chosen = all;
        }
        let bodies = chosen.iter().flat_map(|made| self.named(false, &made.runs).bodies.clone()).collect();
        (!chosen.is_empty()).then_some(bodies)
    }
}

/// Whether the call is to the method of a function interface of a library.
pub fn is_function(call: &Member) -> bool {
    FUNCTIONS.iter().any(|one| call.owner.starts_with(one))
}

/// Whether the receiver is a bean asked of the context of another object, which can have a manager of its own.
pub fn elsewhere(program: &Program, flow: &MethodFlow, at: usize) -> bool {
    let origins = Origins::new(flow);
    let foreign = |made: &u32| {
        let made = *made as usize;
        let asks = flow
            .call(made)
            .is_some_and(|call| &*call.name == "getBean" && program.index.is_subtype(&call.owner, BEANS));
        let context = || origins.identity(flow.receiver(made)).terminals;
        asks && context().items().iter().any(|source| flow.call(*source as usize).is_some())
    };
    origins.identity(flow.receiver(at)).terminals.items().iter().any(foreign)
}

/// Whether the call goes straight to one method, which its class cannot replace.
pub fn direct(flow: &MethodFlow, at: usize) -> bool {
    flow.is(at, INVOKESTATIC) || flow.is(at, INVOKESPECIAL)
}

pub fn annotated(body: &MethodFlow, desc: &str) -> bool {
    body.owner.class.annotation(desc).is_some()
}

/// Whether the method can run on another thread. `@EnableAsync` may be in a module this one does not see.
pub fn asynchronous(body: &MethodFlow) -> bool {
    body.def().annotation(ASYNC).is_some() || annotated(body, ASYNC)
}

/// Whether the method opens a transaction by hand, so that what fails inside may belong to that one.
pub fn by_hand(program: &Program, body: &MethodFlow) -> bool {
    let opens = |call: &Member| {
        &*call.name == "getTransaction" && program.index.is_subtype(&call.owner, super::managers::MANAGER)
    };
    (0..body.len()).any(|at| body.call(at).is_some_and(|call| opens(call)))
}

/// The function objects by the slot of the parameter of the body that receives them.
pub fn bind(body: &MethodFlow, handed: &[(usize, Work)]) -> Vec<(u32, Work)> {
    handed.iter().map(|(position, work)| (body.parameter_slot(*position), work.clone())).collect()
}
