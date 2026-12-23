//! The starts Spring makes: a call to an `@Async` method through another object, and a published event with a
//! listener that is `@Async`. A listener that is not runs before the publisher is done, after the commit when it
//! waits for one, so what it starts counts as the publisher's.
use super::{Start, started};
use crate::java::bytecode::class::{ACC_STATIC, Method};
use crate::java::bytecode::code::opcodes::NEW;
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::classes::index::{ACC_FINAL, ACC_PRIVATE};
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::flow::walk::Walker;
use crate::java::effects::kinds::summaries::{self, Call, Sum, Summaries};
use crate::java::effects::writes::events::Events;

const ASYNC: &str = "Lorg/springframework/scheduling/annotation/Async;";
const ENABLE: &str = "Lorg/springframework/scheduling/annotation/EnableAsync;";

pub fn async_enabled(program: &Program) -> bool {
    program.index.project_classes().iter().any(|node| node.class.annotation(ENABLE).is_some())
}

/// The executor `@Async` names for the method (`default` when it names none), when Spring's proxy would run it
/// apart.
fn asynchronous(owner: &Loaded, method: &Method) -> Option<String> {
    if method.access & (ACC_STATIC | ACC_PRIVATE | ACC_FINAL) != 0 || &*method.name == "<init>" {
        return None;
    }
    let annotation = method.annotation(ASYNC).or_else(|| owner.class.annotation(ASYNC))?;
    let named = annotations::strings(Some(annotation), "value").into_iter().find(|name| !name.is_empty());
    Some(named.unwrap_or_else(|| "default".to_string()))
}

/// The `@Async` bodies the call runs: the declared method, or every implementation of an abstract one.
fn bodies(program: &Program, call: &Call) -> Vec<(String, String)> {
    let (owner, name, desc) = (&call.target.owner, &call.target.name, &call.target.desc);
    let Some((declaring, method)) = program.declaration(owner, name, desc) else { return Vec::new() };
    let one = |declaring: &Loaded, method: usize| {
        let executor = asynchronous(declaring, declaring.method(method))?;
        Some((executor, program::key(&declaring.class.name, name, desc)))
    };
    if !program::is_abstract(declaring.method(method)) {
        return one(&declaring, method).into_iter().collect();
    }
    let implementations = program.index.implementations(&declaring.class.name);
    let concrete = implementations.iter().filter_map(|node| {
        let (declaring, method) = program.declaration(&node.class.name, name, desc)?;
        (!program::is_abstract(declaring.method(method))).then(|| one(&declaring, method))
    });
    concrete.collect::<Option<Vec<_>>>().unwrap_or_default()
}

/// Whether the call reaches the object's own proxy: not `this`, and not an object the method makes itself.
fn proxied(call: &Call) -> bool {
    let flow = &call.flow;
    if flow.call(call.index).is_none() || !flow.analyzed() {
        return false;
    }
    let receiver = Origins::new(flow).identity(flow.receiver(call.index));
    let own = flow.def().access & ACC_STATIC == 0 && receiver.parameters.contains(0);
    !own && !receiver.terminals.items().iter().any(|made| flow.is(*made as usize, NEW))
}

pub fn detached(program: &Program, walker: &Walker<'_>, call: &Call) -> Option<Vec<Start>> {
    let bodies = bodies(program, call);
    if bodies.is_empty() {
        return None;
    }
    if !proxied(call) {
        return None;
    }
    let returns = object_name(descriptor::returns(&call.target.desc));
    let handle = returns.is_some_and(|kind| super::tasks::future(program, kind));
    if handle && super::tasks::joins(program, walker, &call.flow) {
        return Some(Vec::new());
    }
    let returned = handle && super::tasks::handed(program, &call.flow, call.index);
    let start = |(executor, task)| Start { returned, ..Start::new("async", executor, task) };
    Some(bodies.into_iter().map(start).collect())
}

/// What publishing the event starts: its `@Async` listeners, and what its other listeners start.
pub fn published(program: &Program, summaries: &Summaries, events: &Events, call: &Call, label: &str) -> Sum {
    let mut found = Sum::default();
    for listener in events.receiving(program, call) {
        let (owner, method) = (&listener.owner.class.name, listener.owner.method(listener.method));
        let handler = summaries::label(owner, &method.name, &method.desc);
        let inner = match asynchronous(&listener.owner, method) {
            Some(executor) => {
                let task = program::key(owner, &method.name, &method.desc);
                started(vec![Start::new("listener", executor, task)], &handler)
            }
            None => {
                let mut inner = summaries.of(program, owner, &method.name, &method.desc);
                for (_, path) in &mut inner.0 {
                    *path = std::rc::Rc::new(std::iter::once(handler.clone()).chain(path.iter().cloned()).collect());
                }
                inner
            }
        };
        for (kind, path) in inner.0 {
            if !found.contains(&kind) {
                let full = std::iter::once(label.to_string()).chain(path.iter().cloned()).collect();
                found.0.push((kind, std::rc::Rc::new(full)));
            }
        }
    }
    found
}
