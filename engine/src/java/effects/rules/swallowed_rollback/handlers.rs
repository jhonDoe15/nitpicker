//! Where an exception goes once it is raised: the handlers that take it, and whether the code goes on after one of
//! them or throws because of it.
use super::leaks::{self, Effects};
use crate::java::bytecode::code::opcodes::{ATHROW, NEW};
use crate::java::bytecode::code::{Operand, TryCatch};
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use std::rc::Rc;
use std::sync::Arc;

pub const RUNTIME: &str = "java/lang/RuntimeException";
const DEPTH: usize = 6;
/// The failures a query has and a write does not.
const OF_A_READ: &[&str] = &[
    "/persistence/NoResultException",
    "/persistence/NonUniqueResultException",
    "/IncorrectResultSizeDataAccessException",
];
/// What the writes of JPA are taken to raise, some subtype of it.
const OF_A_WRITE: &[&str] = &["/persistence/PersistenceException", "/dao/DataAccessException"];

/// An exception that can be raised. `open` when it may be a subtype of `kind`; `marked` holds the calls down to the
/// one that marked the transaction; `at` is the call inside a function object where that happened.
#[derive(Clone)]
pub struct Exc {
    pub kind: Arc<str>,
    pub open: bool,
    pub marked: Option<Rc<Vec<String>>>,
    pub at: Option<(Rc<MethodFlow>, usize)>,
}

impl Exc {
    pub fn new(kind: &str, open: bool) -> Exc {
        Exc { kind: Arc::from(kind), open, marked: None, at: None }
    }
}

/// Adds the exception unless one like it is there.
pub fn add(found: &mut Vec<Exc>, exc: Exc) {
    let same = |one: &Exc| one.kind == exc.kind && one.open == exc.open && one.marked.is_some() == exc.marked.is_some();
    if !found.iter().any(same) {
        found.push(exc);
    }
}

fn blocks(flow: &MethodFlow) -> &[TryCatch] {
    flow.def().code.as_ref().map_or(&[], |code| &code.try_catch[..])
}

/// Whether a `catch` covers the node.
pub fn covered(flow: &MethodFlow, at: usize) -> bool {
    blocks(flow).iter().any(|block| block.kind.is_some() && (block.start..block.end).contains(&(at as u32)))
}

/// The handlers that can take the exception raised at the node, as positions in the table, and whether it can get
/// past all of them.
fn taking(program: &Program, flow: &MethodFlow, at: usize, exc: &Exc) -> (Vec<usize>, bool) {
    let mut found = Vec::new();
    for (position, block) in blocks(flow).iter().enumerate() {
        let Some(kind) = block.kind.as_deref().filter(|_| (block.start..block.end).contains(&(at as u32))) else {
            continue;
        };
        if program.index.is_subtype(&exc.kind, kind) {
            found.push(position);
            return (found, false);
        }
        let project = program.index.is_project(kind) && &*exc.kind == RUNTIME;
        if exc.open && !project && !unwritten(&exc.kind, kind) && program.index.is_subtype(kind, &exc.kind) {
            found.push(position);
        }
    }
    (found, true)
}

/// Whether a write that raises some subtype of `raised` never raises the `caught` one.
fn unwritten(raised: &str, caught: &str) -> bool {
    OF_A_WRITE.iter().any(|end| raised.ends_with(end)) && OF_A_READ.iter().any(|end| caught.ends_with(end))
}

/// What an `athrow` throws: the object it just made or was handed by a call, else the one that was `caught`.
pub fn thrown(flow: &MethodFlow, at: usize, caught: Option<&Exc>) -> Option<Exc> {
    let identity = Origins::new(flow).identity(flow.top(at));
    for source in identity.terminals.items() {
        let source = *source as usize;
        if let Some(Operand::Type(kind)) = flow.insn(source).filter(|_| flow.is(source, NEW)).map(|i| &i.operand) {
            return Some(Exc::new(kind, false));
        }
        let returned = flow.call(source).and_then(|call| object_name(descriptor::returns(&call.desc)));
        if let Some(kind) = returned {
            return Some(Exc::new(kind, true));
        }
    }
    match caught {
        Some(caught) => Some(caught.clone()),
        None if identity.terminals.is_empty() && identity.parameters.is_empty() => None,
        None => Some(Exc::new(RUNTIME, true)),
    }
}

#[derive(Default)]
pub struct Followed {
    pub escapes: Vec<Exc>,
    /// The handlers after which the code goes on, as positions in the table.
    pub goes_on: Vec<usize>,
}

pub fn follow(program: &Program, flow: &MethodFlow, at: usize, exc: &Exc) -> Followed {
    let mut found = Followed::default();
    step(program, flow, at, exc, 0, &mut found);
    found.goes_on.sort_unstable();
    found
}

fn step(program: &Program, flow: &MethodFlow, at: usize, exc: &Exc, depth: usize, found: &mut Followed) {
    let (handlers, passes) = taking(program, flow, at, exc);
    for position in handlers {
        let handler = blocks(flow)[position].handler as usize;
        let effects = Effects::of_handler(flow, handler);
        let walked = leaks::search(program, flow, handler, &effects);
        if walked.returns {
            found.goes_on.push(position);
        }
        if depth >= DEPTH {
            continue;
        }
        for node in walked.throws {
            let next = match flow.is(node, ATHROW) {
                true => thrown(flow, node, Some(exc)),
                false => Some(Exc::new(RUNTIME, true)),
            };
            if let Some(next) = next {
                let next = Exc { marked: exc.marked.clone(), at: exc.at.clone(), ..next };
                step(program, flow, node, &next, depth + 1, found);
            }
        }
    }
    if passes {
        add(&mut found.escapes, exc.clone());
    }
}

/// The handler at a position of the table.
pub fn handler(flow: &MethodFlow, position: usize) -> usize {
    blocks(flow)[position].handler as usize
}

/// The exceptions the handler names, as the code writes them.
pub fn caught(flow: &MethodFlow, position: usize) -> String {
    let wanted = blocks(flow)[position].handler;
    let mut names: Vec<String> = Vec::new();
    for block in blocks(flow).iter().filter(|block| block.handler == wanted) {
        let Some(kind) = block.kind.as_deref() else { continue };
        let name = kind[kind.rfind('/').map_or(0, |slash| slash + 1)..].replace('$', ".");
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names.join(" | ")
}
