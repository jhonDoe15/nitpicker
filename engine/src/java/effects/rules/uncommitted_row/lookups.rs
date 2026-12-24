//! Where work on another thread looks the saved row up by its id: a query method of a repository of the entity, or
//! `find` and `getReference` of an `EntityManager`, in the work itself or in a method of the build it hands the id.
//! Work that does something slow before it looks, or that tries again, meets the row late and is left out.
use super::rows;
use super::slow::{Slow, sleeps};
use super::values::{Bound, Given, Tracer};
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::classes::annotations::Annotated;
use crate::java::effects::flow::lambdas::Use;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::reach;
use crate::java::effects::kinds::summaries::{self, Call, Summaries};
use crate::java::effects::races::repositories::Repositories;
use crate::java::effects::scopes::RETRYABLE;
use std::cell::Cell;
use std::rc::Rc;

const DEPTH: usize = 5;
const READS: &[&str] = &["find", "get", "read", "query", "search", "load", "fetch", "lookup", "exists"];
/// What follows the property in a query method that does not ask for the row of that id.
const OTHERS: &[&str] = &["Not", "LessThan", "GreaterThan", "Before", "After", "In"];

/// The calls from the work to the lookup, the lookup last.
pub type Path = Vec<String>;

pub struct Search<'s, 'a> {
    pub tracer: &'s Tracer<'a>,
    pub repositories: &'s Repositories<'a>,
    slow: Slow<'s, 'a>,
    waited: Cell<bool>,
}

/// The argument of a query method that is the id of the row it asks for.
fn id_argument(name: &str, ids: &[String]) -> Option<usize> {
    if !READS.iter().any(|verb| name.starts_with(verb)) {
        return None;
    }
    if name == "getOne" || name == "getById" {
        return Some(0);
    }
    let (_, properties) = name.split_once("By")?;
    let asks = |part: &str| {
        let named = |id: &str| {
            let rest = part.get(..id.len()).filter(|start| start.eq_ignore_ascii_case(id)).map(|_| &part[id.len()..]);
            let next = |rest: &str| rest.chars().next().is_none_or(char::is_uppercase);
            rest.is_some_and(|rest| next(rest) && !OTHERS.iter().any(|other| rest.starts_with(other)))
        };
        named("Id") || ids.iter().any(|id| named(id))
    };
    properties.split("And").position(asks)
}

impl<'s, 'a> Search<'s, 'a> {
    pub fn new(tracer: &'s Tracer<'a>, repositories: &'s Repositories<'a>, kinds: &'s Summaries) -> Search<'s, 'a> {
        Search { tracer, repositories, slow: Slow::new(tracer, kinds), waited: Cell::new(false) }
    }

    pub fn find(&self, at: &Bound) -> Option<Path> {
        self.within(at, 0).filter(|_| !self.waited.get())
    }

    fn within(&self, at: &Bound, depth: usize) -> Option<Path> {
        let flow = &at.flow;
        if depth > DEPTH || at.slots.is_empty() || !flow.analyzed() {
            return None;
        }
        if flow.def().any_annotation(RETRYABLE).is_some() {
            self.waited.set(true);
            return None;
        }
        let failing = reach::handled_only(flow);
        let made = self.tracer.program.lambdas(flow);
        for index in (0..flow.len()).filter(|index| !failing[*index]) {
            let found = match flow.call(index) {
                Some(call) => self.call(at, index, call, depth),
                None => made.iter().filter(|made| made.index == index).find_map(|made| self.function(at, made, depth)),
            };
            if found.is_some() || self.waited.get() {
                return found;
            }
        }
        None
    }

    fn call(&self, at: &Bound, index: usize, call: &std::sync::Arc<Member>, depth: usize) -> Option<Path> {
        let label = || summaries::label(&call.owner, &call.name, &call.desc);
        if self.asks(at, index, call) {
            self.waited.set(self.polls(&at.flow, index));
            return Some(vec![label()]);
        }
        let site = Call { flow: at.flow.clone(), index, target: call.clone() };
        let receiver = at.flow.receiver(index).and_then(|value| self.tracer.value(at, Some(value), 1));
        let inner = self.tracer.bound(at, index, call, receiver, 1).and_then(|body| self.within(&body, depth + 1));
        if inner.is_none() && self.slow.call(&site) {
            self.waited.set(true);
        }
        inner.map(|path| std::iter::once(label()).chain(path).collect())
    }

    /// The body of a function object the work makes, which knows what it captures.
    fn function(&self, at: &Bound, made: &Use, depth: usize) -> Option<Path> {
        captured(self.tracer, at, made).iter().find_map(|body| self.within(body, depth + 1))
    }

    /// Whether a loop asks and sleeps until the row is there.
    fn polls(&self, flow: &Rc<MethodFlow>, index: usize) -> bool {
        let waits = |at: usize| flow.call(at).is_some_and(|call| sleeps(call));
        let loops = self.tracer.program.loops(flow);
        loops.iter().any(|round| round.contains(index) && (0..flow.len()).any(|at| round.contains(at) && waits(at)))
    }

    fn asks(&self, at: &Bound, index: usize, call: &Member) -> bool {
        let (flow, program) = (&at.flow, self.tracer.program);
        let Some(row) = &self.tracer.row else { return false };
        let (index_of, entity) = (&program.index, &row.entity);
        let same = |kind: &str| index_of.is_subtype(entity, kind) || index_of.is_subtype(kind, entity);
        let given = |argument: usize| self.tracer.value(at, flow.argument(index, argument), 0);
        let is_id = |argument: usize| matches!(given(argument), Some(Given::Id));
        if rows::manager(program, &call.owner) {
            let class = |node: &u32| match flow.insn(*node as usize).map(|insn| &insn.operand) {
                Some(Operand::Ldc(Const::Class(kind))) => same(kind),
                _ => false,
            };
            let named = flow.argument(index, 0).is_some_and(|value| value.iter().any(class));
            return ["find", "getReference"].contains(&&*call.name) && named && is_id(1);
        }
        let Some(repository) = self.repositories.receiver(flow, index) else { return false };
        let shift = usize::from(&*call.owner != repository && flow.receiver(index).is_none());
        let asked = id_argument(&call.name, &row.ids).map(|argument| argument + shift);
        let fits = |argument: &usize| *argument < descriptor::argument_count(&call.desc);
        asked.filter(fits).is_some_and(is_id) && self.repositories.entity(&repository).is_some_and(|kind| same(&kind))
    }
}

/// The bodies of a function object, with what is known of the values it captures.
pub fn captured(tracer: &Tracer<'_>, at: &Bound, made: &Use) -> Vec<Bound> {
    let values = at.flow.operands(made.index);
    let known = |body: &Rc<MethodFlow>| {
        let own = u32::from(body.def().access & ACC_STATIC == 0);
        let slot = |position: u32| match position.checked_sub(own) {
            Some(parameter) => body.parameter_slot(parameter as usize),
            None => 0,
        };
        let given = |(position, value): (usize, &&[u32])| {
            Some((slot(position as u32), tracer.value(at, Some(value), 1)?))
        };
        Bound { flow: body.clone(), slots: values.iter().enumerate().filter_map(given).collect() }
    };
    if at.flow.dynamic(made.index).is_some() {
        return made.bodies.iter().map(known).collect();
    }
    let Some(object) = tracer.value(at, Some(&[made.index as u32]), 1) else { return Vec::new() };
    made.bodies.iter().map(|body| Bound { flow: body.clone(), slots: vec![(0, object.clone())] }).collect()
}
