//! Where an exception goes once it is raised: the handlers that take it, and whether the code goes on after one of
//! them or throws because of it.
use super::super::facts::Facts;
use super::super::failures::exceptions::{self, Exc, Known, add};
use super::effects::{Changed, Effects, into_handler};
use super::path::{Ends, Paths, Start};
use super::values::{self, Locals, Value};
use crate::java::bytecode::code::TryCatch;
use crate::java::bytecode::code::opcodes::ATHROW;
use crate::java::effects::flow::method::MethodFlow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

const DEPTH: usize = 6;

fn blocks(flow: &MethodFlow) -> &[TryCatch] {
    flow.def().code.as_ref().map_or(&[], |code| &code.try_catch[..])
}

fn covers(block: &TryCatch, at: usize) -> bool {
    (block.start..block.end).contains(&(at as u32))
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

/// A handler after which the code goes on, as its position in the table, and what the method then returns.
#[derive(Clone)]
pub struct Swallowed {
    pub position: usize,
    /// The call or `throw` whose failure the handler took.
    pub from: usize,
    pub returns: Vec<Value>,
}

#[derive(Default)]
pub struct Followed {
    pub escapes: Vec<Exc>,
    pub goes_on: Vec<Swallowed>,
}

type Key = (usize, usize, Arc<str>, Known, bool, bool);

pub struct Follower<'a> {
    facts: Rc<Facts<'a>>,
    paths: Paths<'a>,
    known: RefCell<HashMap<Key, Rc<Followed>>>,
    before: RefCell<HashMap<usize, Rc<Vec<Option<Locals>>>>>,
}

impl<'a> Follower<'a> {
    pub fn new(facts: Rc<Facts<'a>>) -> Follower<'a> {
        let paths = Paths::new(facts.program, facts.bodies.clone());
        Follower {
            facts,
            paths,
            known: RefCell::default(),
            before: RefCell::default(),
        }
    }

    fn before(&self, flow: &MethodFlow) -> Rc<Vec<Option<Locals>>> {
        if let Some(known) = self.before.borrow().get(&flow.id) {
            return known.clone();
        }
        let found = Rc::new(values::before(self.facts.program, flow));
        self.before.borrow_mut().insert(flow.id, found.clone());
        found
    }

    /// Whether some `catch` around the node lets the method go on.
    pub fn can_go_on(&self, flow: &MethodFlow, at: usize) -> bool {
        let mut around = blocks(flow)
            .iter()
            .filter(|block| block.kind.is_some() && covers(block, at))
            .peekable();
        if around.peek().is_none() {
            return false;
        }
        let returning = self.paths.calls.returning(flow);
        around.any(|block| returning.get(block.handler as usize) == Some(&true))
    }

    /// The handlers that can take the exception raised at the node, as positions in the table, and whether it can
    /// get past all of them.
    fn taking(&self, flow: &MethodFlow, at: usize, exc: &Exc) -> (Vec<usize>, bool) {
        let index = &self.facts.program.index;
        let mut found = Vec::new();
        for (position, block) in blocks(flow).iter().enumerate().filter(|(_, block)| covers(block, at)) {
            let Some(kind) = block.kind.as_deref() else { continue };
            if index.is_subtype(&exc.kind, kind) {
                found.push(position);
                return (found, false);
            }
            if exc.may_be(index, kind) {
                found.push(position);
            }
        }
        (found, true)
    }

    pub fn follow(&self, flow: &MethodFlow, at: usize, exc: &Exc) -> Rc<Followed> {
        let key = (
            flow.id,
            at,
            exc.kind.clone(),
            exc.known.clone(),
            exc.direct,
            exc.marked.is_some(),
        );
        if let Some(known) = self.known.borrow().get(&key) {
            return known.clone();
        }
        let mut found = Followed::default();
        self.step(flow, at, exc, 0, &mut found);
        found.goes_on.sort_by_key(|one| one.position);
        let found = Rc::new(found);
        self.known.borrow_mut().insert(key, found.clone());
        found
    }

    fn step(&self, flow: &MethodFlow, at: usize, exc: &Exc, depth: usize, found: &mut Followed) {
        let (handlers, passes) = self.taking(flow, at, exc);
        for position in handlers {
            let handler = handler(flow, position);
            let effects = Effects::of_handler(self.facts.program, flow, at, handler);
            let locals = into_handler(&self.before(flow), at);
            let start = Start {
                at: handler,
                locals,
                made: Vec::new(),
            };
            let ends = self.paths.ends(flow, start, &effects, Some(exc));
            if !ends.returns.is_empty() {
                found.goes_on.push(Swallowed {
                    position,
                    from: at,
                    returns: ends.returns,
                });
            }
            if depth >= DEPTH {
                continue;
            }
            for node in ends.throws {
                let next = if flow.is(node, ATHROW) {
                    exceptions::thrown(self.facts.program, flow, node, Some(exc))
                } else {
                    Some(Exc::at_least(exceptions::RUNTIME))
                };
                if let Some(next) = next {
                    self.step(
                        flow,
                        node,
                        &Exc {
                            marked: exc.marked.clone(),
                            ..next
                        },
                        depth + 1,
                        found,
                    );
                }
            }
        }
        if passes {
            add(&mut found.escapes, exc.clone());
        }
    }

    /// What the handler changes.
    pub fn changed(&self, flow: &MethodFlow, one: &Swallowed) -> Changed {
        Effects::of_handler(self.facts.program, flow, one.from, handler(flow, one.position)).changed
    }

    /// How the caller goes on after a call that returned this after a failure inside.
    pub fn after_call(&self, flow: &MethodFlow, at: usize, value: Value, changed: Changed) -> Ends {
        let effects = Effects::of_call(flow, at, changed);
        let locals = into_handler(&self.before(flow), at);
        let start = Start {
            at: at + 1,
            locals,
            made: vec![(at as u32, value)],
        };
        self.paths.ends(flow, start, &effects, None)
    }
}
