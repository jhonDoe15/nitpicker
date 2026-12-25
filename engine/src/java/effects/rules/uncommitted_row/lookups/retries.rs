//! Whether the work looks again when it does not find the row: something runs the method or the lookup again, a loop
//! goes round until the row is there, or the work waits and starts over.
use super::slow::Slow;
use crate::java::bytecode::class::ClassFile;
use crate::java::bytecode::pool::Member;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use crate::java::effects::flow::reach;
use crate::java::effects::kinds::summaries::Call;
use crate::java::effects::scopes::{self, RETRYABLE, annotated};
use std::rc::Rc;

const POLLS: &str = "org/awaitility/core/ConditionFactory";
/// Calls that start work later, which a miss may hand the same work to.
const LATER: &[&str] = &["delayedExecutor", "schedule"];

/// Whether an annotation of the method, its class or a type that declares it runs the method again when it fails.
pub fn retried(program: &Program, flow: &MethodFlow) -> bool {
    let ancestors = program.index.ancestors(flow.owner_name());
    let declares = |class: &ClassFile| {
        let same = |name: &str, desc: &str| *name == *flow.def().name && *desc == *flow.def().desc;
        let mut methods = class.methods.iter().filter(|method| same(&method.name, &method.desc));
        methods.any(|method| annotated(class, method, RETRYABLE).is_some())
    };
    let kinds = std::iter::once(flow.owner_name()).chain(ancestors.order.iter().map(|kind| &**kind));
    kinds
        .filter_map(|kind| program.index.library(kind))
        .any(|header| header.class().is_some_and(declares))
}

/// Whether the call runs the function object it is given until it succeeds.
pub fn repeats(program: &Program, call: &Member) -> bool {
    scopes::retrying(program, call) || program.index.is_subtype(&call.owner, POLLS)
}

/// Whether the method looks again after the lookup at `index`; `asks` tells which of its calls are lookups.
pub fn again(
    program: &Program,
    slow: &Slow<'_, '_>,
    flow: &Rc<MethodFlow>,
    index: usize,
    asks: &dyn Fn(usize) -> bool,
) -> bool {
    let site = |at: usize| {
        flow.call(at).map(|target| Call {
            flow: flow.clone(),
            index: at,
            target: target.clone(),
        })
    };
    let pauses = |at: usize| site(at).is_some_and(|call| slow.pauses(&call));
    let round = |at: usize| {
        let loops = program.loops(flow);
        let inside = loops.iter().filter(|round| round.contains(index));
        inside.clone().any(|round| round.contains(at) && pauses(at)) || inside.clone().any(|round| round.attempt(index))
    };
    if (0..flow.len()).any(round) {
        return true;
    }
    let next = reach::after(flow, index, false);
    let sometimes = |at: usize| next[at] && !reach::always(flow, index, at);
    let itself = |at: usize| {
        flow.call(at)
            .is_some_and(|call| call.name == flow.def().name && call.desc == flow.def().desc)
    };
    (0..flow.len()).any(|at| {
        let later = flow.call(at).is_some_and(|call| LATER.contains(&&*call.name));
        if !(later || pauses(at)) || !sometimes(at) {
            return false;
        }
        let rest = reach::after(flow, at, false);
        later || (0..flow.len()).any(|then| rest[then] && (asks(then) || itself(then)))
    })
}
