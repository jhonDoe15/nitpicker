//! Where work on another thread looks the saved row up by its id: a query method of a repository of the entity, or
//! `find` and `getReference` of an `EntityManager`, in the work itself or in a method of the build it hands the id.
//! Work that does something slow before it looks, or that tries again, meets the row late and is left out.
mod queries;
mod retries;
mod slow;

use super::rows;
use super::values::{Bound, Given, Tracer};
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::INVOKESTATIC;
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::flow::lambdas::Use;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::reach;
use crate::java::effects::kinds::summaries;
use crate::java::effects::kinds::summaries::Summaries;
use crate::java::effects::kinds::targets::Call;
use crate::java::effects::races::repositories::Repositories;
use slow::Slow;
use std::cell::Cell;
use std::rc::Rc;

const DEPTH: usize = 5;
const STAGE: &str = "java/util/concurrent/CompletionStage";
/// The calls from the work to the lookup, the lookup last.
pub type Path = Vec<String>;

pub struct Search<'s, 'a> {
    pub tracer: &'s Tracer<'a>,
    pub repositories: &'s Repositories<'a>,
    slow: Slow<'s, 'a>,
    waited: Cell<bool>,
}

impl<'s, 'a> Search<'s, 'a> {
    pub fn new(tracer: &'s Tracer<'a>, repositories: &'s Repositories<'a>, kinds: &'s Summaries) -> Search<'s, 'a> {
        Search {
            tracer,
            repositories,
            slow: Slow::new(tracer, kinds),
            waited: Cell::new(false),
        }
    }

    pub fn find(&self, at: &Bound) -> Option<Path> {
        self.within(at, 0).filter(|_| !self.waited.get())
    }

    fn within(&self, at: &Bound, depth: usize) -> Option<Path> {
        let flow = &at.flow;
        if depth > DEPTH || at.slots.is_empty() || !flow.analyzed() {
            return None;
        }
        if retries::retried(self.tracer.program, flow) {
            self.waited.set(true);
            return None;
        }
        let failing = reach::handled_only(flow);
        let made = self.tracer.program.lambdas(flow);
        for index in (0..flow.len()).filter(|index| !failing[*index]) {
            let found = match flow.call(index) {
                Some(call) => self.call(at, index, call, depth),
                None => made
                    .iter()
                    .filter(|made| made.index == index)
                    .find_map(|made| self.function(at, made, depth)),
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
            if self.falls_back(at, index) {
                return None;
            }
            let handed = |value: &&[u32]| matches!(self.tracer.value(at, Some(value), 1), Some(Given::Row | Given::Id));
            let asks = |then: usize| at.flow.call(then).is_some() && at.flow.operands(then).iter().any(handed);
            self.waited
                .set(retries::again(self.tracer.program, &self.slow, &at.flow, index, &asks));
            return Some(vec![label()]);
        }
        let site = Call {
            flow: at.flow.clone(),
            index,
            target: call.clone(),
        };
        let receiver = at
            .flow
            .receiver(index)
            .and_then(|value| self.tracer.value(at, Some(value), 1));
        let inner = self
            .tracer
            .bound(at, index, call, receiver, 1)
            .and_then(|body| self.within(&body, depth + 1));
        if inner.is_none() && self.slow.call(&site) {
            self.waited.set(true);
        }
        inner.map(|path| std::iter::once(label()).chain(path).collect())
    }

    /// The body of a function object the work makes, which knows what it captures. One that another stage runs when
    /// it is done waits for that stage.
    fn function(&self, at: &Bound, made: &Use, depth: usize) -> Option<Path> {
        let program = self.tracer.program;
        let consumer = made.consumer.and_then(|index| Some((index, at.flow.call(index)?)));
        if consumer.is_some_and(|(_, call)| retries::repeats(program, call)) {
            self.waited.set(true);
            return None;
        }
        let follows = |(index, call): (usize, &std::sync::Arc<Member>)| {
            !at.flow.is(index, INVOKESTATIC) && program.index.is_subtype(&call.owner, STAGE)
        };
        if consumer.is_some_and(follows) {
            return None;
        }
        captured(self.tracer, at, made)
            .iter()
            .find_map(|body| self.within(body, depth + 1))
    }

    /// Whether the work goes on with the row it was handed when it finds none.
    fn falls_back(&self, at: &Bound, index: usize) -> bool {
        let flow = &at.flow;
        let origins = Origins::new(flow);
        let kept = |call: usize| {
            let found = origins
                .identity(flow.receiver(call))
                .terminals
                .items()
                .contains(&(index as u32));
            found && matches!(self.tracer.value(at, flow.argument(call, 0), 1), Some(Given::Row))
        };
        let falls = |call: &Member| &*call.owner == "java/util/Optional" && &*call.name == "orElse";
        (0..flow.len()).any(|call| flow.call(call).is_some_and(|target| falls(target)) && kept(call))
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
        let Some(repository) = self.repositories.receiver(flow, index) else {
            return false;
        };
        let shift = usize::from(*call.owner != repository && flow.receiver(index).is_none());
        let declared = program.declaration(&repository, &call.name, &call.desc);
        let method = declared.as_ref().map(|(owner, method)| owner.method(*method));
        let asked = queries::id_argument(&call.name, method, &row.ids).map(|argument| argument + shift);
        let fits = |argument: &usize| *argument < descriptor::argument_count(&call.desc);
        asked.filter(fits).is_some_and(is_id) && self.repositories.entity(&repository).is_some_and(|kind| same(&kind))
    }
}

/// The slot of a captured value in the body of a function object.
pub fn slot(body: &MethodFlow, position: usize) -> u32 {
    let own = usize::from(body.def().access & ACC_STATIC == 0);
    position
        .checked_sub(own)
        .map_or(0, |parameter| body.parameter_slot(parameter))
}

/// The bodies of a function object, with what is known of the values it captures.
pub fn captured(tracer: &Tracer<'_>, at: &Bound, made: &Use) -> Vec<Bound> {
    let values = at.flow.operands(made.index);
    let known = |body: &Rc<MethodFlow>| {
        let given =
            |(position, value): (usize, &&[u32])| Some((slot(body, position), tracer.value(at, Some(value), 1)?));
        Bound {
            flow: body.clone(),
            slots: values.iter().enumerate().filter_map(given).collect(),
        }
    };
    if at.flow.dynamic(made.index).is_some() {
        return made.bodies.iter().map(known).collect();
    }
    let Some(object) = tracer.value(at, Some(&[made.index as u32]), 1) else {
        return Vec::new();
    };
    made.bodies
        .iter()
        .map(|body| Bound {
            flow: body.clone(),
            slots: vec![(0, object.clone())],
        })
        .collect()
}
