//! `memo/Memo.java`: code that runs once and keeps its result. A branch that fills a static field when the field
//! is still empty is "guarded", and a function given to `computeIfAbsent` on a static map with a constant key runs
//! "once"; calls in either are not calls the surrounding code repeats. For the loop rule, a branch that runs only
//! when a map does not hold a key yet and then puts that key (`if (!seen.containsKey(k)) seen.put(k, find(k))`), and a
//! function given to `computeIfAbsent`, run once per distinct key ("keyed").
use super::flow::lambdas::Use;
use super::flow::method::{MethodFlow, Sources};
use super::flow::origins::Origins;
use super::flow::program::Program;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{
    ATHROW, GETFIELD, GETSTATIC, GOTO, ICONST_M1, IFEQ, IFNE, IFNONNULL, IFNULL, INVOKESTATIC, IRETURN, NEW, PUTSTATIC,
    RETURN, SIPUSH,
};
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::index::ACC_FINAL;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub struct Memo<'a> {
    program: &'a Program,
    branches: RefCell<HashMap<usize, Rc<Vec<(usize, usize)>>>>,
    keyed: RefCell<HashMap<usize, Rc<Vec<(usize, usize)>>>>,
}

fn tests_zero(opcode: i32) -> bool {
    [IFNULL, IFNONNULL, IFEQ, IFNE]
        .iter()
        .any(|test| i32::from(*test) == opcode)
}

fn returns(opcode: i32) -> bool {
    (i32::from(IRETURN)..=i32::from(RETURN)).contains(&opcode)
}

/// Whether the branch at `index` to `target` only tests the field: nothing else jumps to where the filled case
/// goes on, or the empty case ends before `target`.
fn pure(flow: &MethodFlow, index: usize, target: usize, skips_when_set: bool) -> bool {
    if skips_when_set {
        let joins = |at: usize| flow.jump(at) == Some(target) && !flow.is(at, GOTO);
        return !(index + 1..target).any(joins);
    }
    let before = (0..target)
        .rev()
        .find(|at| flow.opcode(*at) >= 0)
        .map_or(-1, |at| flow.opcode(at));
    before == i32::from(GOTO) || before == i32::from(ATHROW) || returns(before)
}

/// The nodes that run only while the field is empty, when they end by filling it.
fn branch(flow: &MethodFlow, index: usize, target: usize, field: &Member) -> Option<(usize, usize)> {
    let skips_when_set = flow.is(index, IFNONNULL) || flow.is(index, IFNE);
    if !pure(flow, index, target, skips_when_set) {
        return None;
    }
    let (from, to) = if skips_when_set {
        (index + 1, target - 1)
    } else {
        (target, flow.len() - 1)
    };
    let fills = |at: &usize| {
        flow.is(*at, PUTSTATIC)
            && flow
                .field(*at)
                .is_some_and(|write| write.owner == field.owner && write.name == field.name)
    };
    let last = (from..=to).filter(fills).last()?;
    Some((from, if skips_when_set { to } else { last }))
}

impl<'a> Memo<'a> {
    pub fn new(program: &'a Program) -> Memo<'a> {
        Memo {
            program,
            branches: RefCell::default(),
            keyed: RefCell::default(),
        }
    }

    pub fn guarded(&self, flow: &MethodFlow, index: usize) -> bool {
        let known = self.branches.borrow().get(&flow.id).cloned();
        let ranges = known.unwrap_or_else(|| {
            let found = Rc::new(Self::find(flow));
            self.branches.borrow_mut().insert(flow.id, found.clone());
            found
        });
        ranges.iter().any(|(from, to)| index >= *from && index <= *to)
    }

    /// Whether the node runs only for a key the map does not hold yet, in a branch that then puts that key.
    pub fn keyed(&self, flow: &MethodFlow, index: usize) -> bool {
        let known = self.keyed.borrow().get(&flow.id).cloned();
        let ranges = known.unwrap_or_else(|| {
            let found = Rc::new(self.find_keyed(flow));
            self.keyed.borrow_mut().insert(flow.id, found.clone());
            found
        });
        ranges.iter().any(|(from, to)| index >= *from && index <= *to)
    }

    /// Whether the function object is the one `computeIfAbsent` runs for a key the map does not hold yet.
    pub fn keyed_once(&self, flow: &MethodFlow, lambda: &Use) -> bool {
        let call = lambda
            .consumer
            .filter(|_| lambda.argument == 1)
            .and_then(|at| flow.call(at));
        let keyed = call.is_some_and(|call| {
            &*call.name == "computeIfAbsent" && self.program.index.is_subtype(&call.owner, "java/util/Map")
        });
        keyed
            && lambda
                .consumer
                .is_some_and(|at| self.lasting(flow, &Origins::new(flow), at))
    }

    /// Whether the map the call at `at` reads outlives the loop around it: a field, a parameter, or a map made
    /// before a loop of this body that holds the call. A map made in the same pass (or in a body with no such loop,
    /// which may itself run per item) starts empty each time.
    fn lasting(&self, flow: &MethodFlow, origins: &Origins<'_>, at: usize) -> bool {
        let made = origins.identity(flow.receiver(at)).terminals;
        let loops = self.program.loops(flow);
        made.items().iter().map(|node| *node as usize).all(|node| {
            let fresh = flow.is(node, NEW) || flow.is(node, INVOKESTATIC);
            !fresh || loops.iter().any(|around| around.contains(at) && !around.contains(node))
        })
    }

    fn find_keyed(&self, flow: &MethodFlow) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        if !flow.analyzed() {
            return found;
        }
        let origins = Origins::new(flow);
        let map_call = |at: usize, name: &str| {
            flow.call(at)
                .is_some_and(|call| &*call.name == name && self.program.index.is_subtype(&call.owner, "java/util/Map"))
        };
        for index in (0..flow.len()).filter(|index| flow.is(*index, IFNE)) {
            let Some(target) = flow.jump(index).filter(|target| *target > index + 1) else {
                continue;
            };
            let tested = origins.identity(flow.operands(index).first().copied()).terminals;
            let [check] = tested.items() else { continue };
            let check = *check as usize;
            if !map_call(check, "containsKey") || !pure(flow, index, target, true) {
                continue;
            }
            let puts = |at: usize| {
                map_call(at, "put")
                    && same(flow, &origins, flow.receiver(at), flow.receiver(check), 0)
                    && same(flow, &origins, flow.argument(at, 0), flow.argument(check, 0), 0)
            };
            if (index + 1..target).any(puts) && self.lasting(flow, &origins, check) {
                found.push((index + 1, target - 1));
            }
        }
        found
    }

    pub fn once(&self, flow: &MethodFlow, lambda: &Use) -> bool {
        let Some(consumer) = lambda.consumer.filter(|_| lambda.argument == 1 && flow.analyzed()) else {
            return false;
        };
        let Some(call) = flow.call(consumer) else {
            return false;
        };
        if &*call.name != "computeIfAbsent" || !self.program.index.is_subtype(&call.owner, "java/util/Map") {
            return false;
        }
        let origins = Origins::new(flow);
        self.all(&origins, flow.receiver(consumer), flow, false)
            && self.all(&origins, flow.argument(consumer, 0), flow, true)
    }

    /// Whether the value can only be a static field (a final one when `constant`) or, when `constant`, a literal.
    fn all(&self, origins: &Origins<'_>, value: Option<Sources<'_>>, flow: &MethodFlow, constant: bool) -> bool {
        if value.is_none() {
            return false;
        }
        let identity = origins.identity(value);
        if identity.terminals.is_empty() || !identity.parameters.is_empty() {
            return false;
        }
        let fixed = |terminal: &u32| {
            let at = *terminal as usize;
            let literal = flow.insn(at).is_some_and(|insn| {
                matches!(insn.operand, Operand::Ldc(_)) || (ICONST_M1..=SIPUSH).contains(&insn.opcode)
            });
            let field =
                flow.is(at, GETSTATIC) && (!constant || flow.field(at).is_some_and(|field| self.final_field(field)));
            field || (constant && literal)
        };
        identity.terminals.items().iter().all(fixed)
    }

    fn final_field(&self, access: &Member) -> bool {
        let Some(owner) = self.program.index.node(&access.owner) else {
            return false;
        };
        owner
            .class
            .fields
            .iter()
            .find(|field| field.name == access.name)
            .is_some_and(|field| field.access & ACC_FINAL != 0)
    }

    fn find(flow: &MethodFlow) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        if !flow.analyzed() {
            return found;
        }
        let origins = Origins::new(flow);
        for index in 0..flow.len() {
            let Some(target) = flow.jump(index).filter(|_| tests_zero(flow.opcode(index))) else {
                continue;
            };
            let operands = flow.operands(index);
            let Some(tested) = operands.first() else {
                continue;
            };
            for terminal in origins.identity(Some(tested)).terminals.items() {
                let read = flow
                    .field(*terminal as usize)
                    .filter(|_| target > index && flow.is(*terminal as usize, GETSTATIC));
                found.extend(read.and_then(|field| branch(flow, index, target, field)));
            }
        }
        found
    }
}

/// Whether two values are the same: the same nodes made them, they are the same parameter, or the same field or
/// method of the same values (`note.id`, `Long.valueOf(note.id)`).
fn same(
    flow: &MethodFlow,
    origins: &Origins<'_>,
    a: Option<Sources<'_>>,
    b: Option<Sources<'_>>,
    depth: usize,
) -> bool {
    let (left, right) = (origins.identity(a), origins.identity(b));
    if !left.terminals.is_empty() && left.terminals.items() == right.terminals.items() {
        return true;
    }
    if left.terminals.is_empty() && right.terminals.is_empty() {
        return !left.parameters.is_empty() && left.parameters.items() == right.parameters.items();
    }
    let (&[one], &[other]) = (left.terminals.items(), right.terminals.items()) else {
        return false;
    };
    let (one, other) = (one as usize, other as usize);
    if depth > 4 || flow.opcode(one) != flow.opcode(other) {
        return false;
    }
    let read = |at: usize| flow.call(at).filter(|_| reads(flow, at));
    let member = |at: usize| flow.field(at).filter(|_| flow.is(at, GETFIELD)).or_else(|| read(at));
    let alike = match (member(one), member(other)) {
        (Some(x), Some(y)) => x.owner == y.owner && x.name == y.name && x.desc == y.desc,
        _ => false,
    };
    let (left, right) = (flow.operands(one), flow.operands(other));
    alike
        && left.len() == right.len()
        && left
            .iter()
            .zip(&right)
            .all(|(x, y)| same(flow, origins, Some(x), Some(y), depth + 1))
}

/// Whether the call only reads: a `get` or `is` call, another instance call with no arguments that does not take
/// or count (`next`, `poll`, `incrementAndGet`), or a static `valueOf`. Two calls of `next()` give different values.
fn reads(flow: &MethodFlow, at: usize) -> bool {
    let Some(call) = flow.call(at) else { return false };
    let name = &*call.name;
    if flow.is(at, INVOKESTATIC) {
        return name == "valueOf";
    }
    let takes = [
        "next",
        "poll",
        "pop",
        "remove",
        "take",
        "increment",
        "decrement",
        "getAnd",
        "random",
    ];
    if takes.iter().any(|start| name.starts_with(start)) || name.ends_with("AndGet") {
        return false;
    }
    name.starts_with("get") || name.starts_with("is") || call.desc.starts_with("()")
}
