//! What a call does to the path it is on: it can throw always, roll the transaction back on purpose, or throw when
//! what it is handed says that something failed.
use super::super::tx::managers::MANAGER;
use super::super::tx::targets::{self, Bodies};
use super::values::onward;
use crate::java::bytecode::class::Method;
use crate::java::bytecode::code::opcodes::{ATHROW, IRETURN, RETURN};
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

const REFLECTION: &[&str] = &[
    "rethrowRuntimeException",
    "rethrowException",
    "handleReflectionException",
    "handleInvocationTargetException",
];
/// Methods of libraries that always throw.
const RETHROW: &[(&str, &[&str])] = &[
    ("org/springframework/util/ReflectionUtils", REFLECTION),
    (
        "org/apache/commons/lang3/exception/ExceptionUtils",
        &["rethrow", "wrapAndThrow"],
    ),
    ("com/google/common/base/Throwables", &["propagate"]),
    ("org/junit/Assert", &["fail"]),
];
/// Methods that give the exception to whoever waits for a future.
const HANDS_ON: &[&str] = &["completeExceptionally", "failedFuture", "failedStage"];
/// Classes whose methods throw when what they are handed is not as it should be.
const CHECKS: &[&str] = &[
    "Assert",
    "Preconditions",
    "Validate",
    "Verify",
    "Asserts",
    "Assertions",
    "Intrinsics",
];
const DEPTH: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Passes,
    /// The code rolls back on purpose, or hands the exception on another way than by throwing it.
    RollsBack,
    Throws,
    /// Throws when a value it is handed comes from the failure.
    Checks,
}

pub struct Calls<'a> {
    program: &'a Program,
    bodies: Rc<Bodies<'a>>,
    known: RefCell<HashMap<(usize, usize), Outcome>>,
    /// What a method does, by its id and how far down it is called.
    ran: RefCell<HashMap<(usize, usize), Outcome>>,
    returning: RefCell<HashMap<usize, Rc<Vec<bool>>>>,
}

fn throws(method: &Method) -> bool {
    let nodes = method.code.iter().flat_map(|code| code.nodes.iter());
    nodes.filter_map(|node| node.insn()).any(|insn| insn.opcode == ATHROW)
}

fn returns(flow: &MethodFlow, at: usize) -> bool {
    (i32::from(IRETURN)..=i32::from(RETURN)).contains(&flow.opcode(at))
}

impl<'a> Calls<'a> {
    pub fn new(program: &'a Program, bodies: Rc<Bodies<'a>>) -> Calls<'a> {
        let (known, ran, returning) = (RefCell::default(), RefCell::default(), RefCell::default());
        Calls {
            program,
            bodies,
            known,
            ran,
            returning,
        }
    }

    fn library(&self, call: &Member) -> Outcome {
        let index = &self.program.index;
        let (owner, name) = (&*call.owner, &*call.name);
        let simple = owner.rsplit(['/', '$']).next().unwrap_or(owner);
        match name {
            "setRollbackOnly" | "rollbackToSavepoint" => Outcome::RollsBack,
            _ if HANDS_ON.contains(&name) => Outcome::RollsBack,
            "rollback" if index.is_subtype(owner, MANAGER) => Outcome::RollsBack,
            _ if RETHROW
                .iter()
                .any(|(class, names)| *class == owner && names.contains(&name)) =>
            {
                Outcome::Throws
            }
            "throwOnFailure" | "orElseThrow" => Outcome::Checks,
            "get" if owner == "java/util/Optional" => Outcome::Checks,
            "requireNonNull" if owner == "java/util/Objects" => Outcome::Checks,
            _ if CHECKS.contains(&simple) => Outcome::Checks,
            _ => Outcome::Passes,
        }
    }

    pub fn outcome(&self, flow: &MethodFlow, at: usize) -> Outcome {
        self.outcome_within(flow, at, 0)
    }

    fn outcome_within(&self, flow: &MethodFlow, at: usize, depth: usize) -> Outcome {
        let Some(call) = flow.call(at) else {
            return Outcome::Passes;
        };
        if let Some(known) = self.known.borrow().get(&(flow.id, at)).filter(|_| depth == 0) {
            return *known;
        }
        let found = match self.library(call) {
            Outcome::Passes if self.work_throws(flow, at) => Outcome::Checks,
            Outcome::Passes => self.any(flow, at, depth),
            found => found,
        };
        if depth == 0 {
            self.known.borrow_mut().insert((flow.id, at), found);
        }
        found
    }

    /// Whether a library runs a function object here that contains a `throw`, as `errors.forEach(e -> { throw e; })`
    /// does.
    fn work_throws(&self, flow: &MethodFlow, at: usize) -> bool {
        if !flow.call(at).is_some_and(|call| targets::runs_works(call)) {
            return false;
        }
        let throwing = |body: &Rc<MethodFlow>| throws(body.def());
        let referred = |target: &Arc<Member>| self.bodies.named(false, target).bodies.iter().any(throwing);
        let uses = self.program.lambdas(flow);
        let mut here = uses.iter().filter(|made| made.consumer == Some(at));
        here.any(|made| made.bodies.iter().any(throwing) || made.reference.as_ref().is_some_and(referred))
    }

    /// Whether the call runs a function object and the code does not show which.
    pub fn unknown_function(&self, flow: &MethodFlow, at: usize) -> bool {
        (self.bodies.of(flow, at).functions || flow.call(at).is_some_and(|call| targets::is_function(call)))
            && self.bodies.functions_run(flow, at).is_none()
    }

    /// The methods of the project that the call can run, and whether each is a function object. `None` when the code
    /// does not show what runs.
    pub fn runs(&self, flow: &MethodFlow, at: usize) -> Option<Vec<(Rc<MethodFlow>, bool)>> {
        let found = self.bodies.of(flow, at);
        let mut runs: Vec<_> = found.bodies.iter().map(|body| (body.clone(), false)).collect();
        if found.functions || flow.call(at).is_some_and(|call| targets::is_function(call)) {
            runs.extend(
                self.bodies
                    .functions_run(flow, at)?
                    .iter()
                    .map(|body| (body.clone(), true)),
            );
        }
        (!found.missing).then_some(runs)
    }

    /// What the call does when any of the methods it can run does it. Code that is not shown can throw what it gets.
    fn any(&self, flow: &MethodFlow, at: usize, depth: usize) -> Outcome {
        let Some(runs) = self.runs(flow, at) else {
            return Outcome::Checks;
        };
        let found: Vec<Outcome> = runs.iter().map(|(body, _)| self.body(body, depth)).collect();
        let order = [Outcome::RollsBack, Outcome::Throws, Outcome::Checks];
        order
            .into_iter()
            .find(|one| found.contains(one))
            .unwrap_or(Outcome::Passes)
    }

    fn body(&self, flow: &Rc<MethodFlow>, depth: usize) -> Outcome {
        if depth >= DEPTH {
            return Outcome::Passes;
        }
        if let Some(known) = self.ran.borrow().get(&(flow.id, depth)) {
            return *known;
        }
        let inner: Vec<Outcome> = (0..flow.len())
            .map(|at| self.outcome_within(flow, at, depth + 1))
            .collect();
        let found = if inner.contains(&Outcome::RollsBack) {
            Outcome::RollsBack
        } else if !going_on(flow, &inner)[0] {
            Outcome::Throws
        } else if throws(flow.def()) || (0..flow.len()).any(|at| self.unknown_function(flow, at)) {
            Outcome::Checks
        } else {
            Outcome::Passes
        };
        self.ran.borrow_mut().insert((flow.id, depth), found);
        found
    }

    /// From which nodes of the method some way leads to a return.
    pub fn returning(&self, flow: &MethodFlow) -> Rc<Vec<bool>> {
        if let Some(known) = self.returning.borrow().get(&flow.id) {
            return known.clone();
        }
        let inner: Vec<Outcome> = (0..flow.len()).map(|at| self.outcome(flow, at)).collect();
        let found = Rc::new(going_on(flow, &inner));
        self.returning.borrow_mut().insert(flow.id, found.clone());
        found
    }
}

/// From which nodes some way leads to a return, when the calls do this. A call that throws leads to the handlers
/// around it.
fn going_on(flow: &MethodFlow, calls: &[Outcome]) -> Vec<bool> {
    let blocks = flow.def().code.as_ref().map_or(&[][..], |code| &code.try_catch[..]);
    let mut from: Vec<Vec<usize>> = vec![Vec::new(); flow.len()];
    for (at, call) in calls.iter().enumerate() {
        let next = match call {
            Outcome::RollsBack => Vec::new(),
            Outcome::Throws => {
                let covers = blocks
                    .iter()
                    .filter(|block| (block.start..block.end).contains(&(at as u32)));
                covers
                    .filter(|block| block.kind.is_some())
                    .map(|block| block.handler as usize)
                    .collect()
            }
            _ => onward(flow, at),
        };
        next.into_iter()
            .filter(|to| *to < flow.len())
            .for_each(|to| from[to].push(at));
    }
    let mut found = vec![false; flow.len()];
    let mut stack: Vec<usize> = (0..flow.len()).filter(|at| returns(flow, *at)).collect();
    while let Some(at) = stack.pop() {
        if !std::mem::replace(&mut found[at], true) {
            stack.extend(&from[at]);
        }
    }
    found
}
