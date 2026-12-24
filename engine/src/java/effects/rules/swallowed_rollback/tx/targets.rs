//! What a call can run: the methods of the project behind it, and the function objects it is handed.
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::opcodes::{INVOKESPECIAL, INVOKESTATIC};
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::Annotated;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::{Program, is_abstract};
use crate::java::effects::starts;
use std::rc::Rc;
use std::sync::Arc;

const ASYNC: &str = "Lorg/springframework/scheduling/annotation/Async;";
const OPERATIONS: &str = "org/springframework/transaction/support/TransactionOperations";
/// Libraries that run a function object before they return.
const RUNS: &[&str] = &["java/util/", "java/lang/Iterable", "kotlin/collections/", "kotlin/sequences/"];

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

/// The function objects a library runs before the call returns.
pub fn run_here(program: &Program, flow: &Rc<MethodFlow>, at: usize) -> Vec<(usize, Work)> {
    let here = flow.call(at).is_some_and(|call| {
        !call.owner.starts_with("java/util/concurrent/") && RUNS.iter().any(|prefix| call.owner.starts_with(prefix))
    });
    if here { handed_over(program, flow, at) } else { Vec::new() }
}

pub fn is_template(program: &Program, call: &Member) -> bool {
    matches!(&*call.name, "execute" | "executeWithoutResult") && program.index.is_subtype(&call.owner, OPERATIONS)
}

/// The checked exceptions a library method declares.
pub fn declared(program: &Program, call: &Member) -> Vec<Arc<str>> {
    let Some(header) = program.index.library(&call.owner) else { return Vec::new() };
    let Some(class) = header.class() else { return Vec::new() };
    let method = class.methods.iter().find(|method| method.name == call.name && method.desc == call.desc);
    let unchecked = |kind: &str| super::attributes::unchecked(&program.index, kind);
    method.map_or(Vec::new(), |method| method.exceptions.iter().filter(|kind| !unchecked(kind)).cloned().collect())
}

/// The bodies of the project that the call at the node can run: one for a `super` call, which no class replaces.
pub fn candidates(program: &Program, flow: &MethodFlow, at: usize, call: &Member) -> Vec<Rc<MethodFlow>> {
    let body = |owner: &str| {
        let (declaring, method) = program.declaration(owner, &call.name, &call.desc)?;
        (!is_abstract(declaring.method(method))).then(|| program.flow(&declaring, method))
    };
    let Some((declaring, method)) = program.declaration(&call.owner, &call.name, &call.desc) else {
        return Vec::new();
    };
    let mut found: Vec<Rc<MethodFlow>> = body(&call.owner).into_iter().collect();
    if flow.is(at, INVOKESPECIAL) {
        return found;
    }
    if is_abstract(declaring.method(method)) || program.replaced(&call.owner, &call.name, &call.desc) {
        for class in program.index.implementations(&call.owner) {
            let below = body(&class.class.name);
            found.extend(below.filter(|one| !found.iter().any(|known| known.id == one.id)));
        }
    }
    found
}

/// Whether the call goes straight to one method, which its class cannot replace.
pub fn direct(flow: &MethodFlow, at: usize) -> bool {
    flow.is(at, INVOKESTATIC) || flow.is(at, INVOKESPECIAL)
}

pub fn annotated(body: &MethodFlow, desc: &str) -> bool {
    body.owner.class.annotation(desc).is_some()
}

pub fn asynchronous(program: &Program, body: &MethodFlow) -> bool {
    starts::async_enabled(program) && (body.def().annotation(ASYNC).is_some() || annotated(body, ASYNC))
}

/// The function objects by the slot of the parameter of the body that receives them.
pub fn bind(body: &MethodFlow, handed: &[(usize, Work)]) -> Vec<(u32, Work)> {
    handed.iter().map(|(position, work)| (body.parameter_slot(*position), work.clone())).collect()
}
