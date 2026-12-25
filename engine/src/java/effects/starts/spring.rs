//! The starts Spring makes: a call to an `@Async` method through another object, and a published event with a
//! listener that is `@Async`. A listener that is not runs before the publisher is done, after the commit when it
//! waits for one, so what it starts counts as the publisher's.
use super::handles::{self, Made};
use super::pools::{Pools, Size};
use super::{Known, Start, started};
use crate::java::bytecode::class::{ACC_STATIC, Method};
use crate::java::bytecode::code::opcodes::GETFIELD;
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::classes::index::{ACC_FINAL, ACC_PRIVATE};
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::kinds::summaries::{self, Call, Sum, Summaries};
use crate::java::effects::writes::events::Events;
use std::rc::Rc;

const ASYNC: &str = "Lorg/springframework/scheduling/annotation/Async;";
const ENABLE: &str = "Lorg/springframework/scheduling/annotation/EnableAsync;";

/// Calls that ask Spring for a bean, which gives its proxy.
const BEANS: handles::Calls = &[
    ("org/springframework/beans/factory/BeanFactory", &["getBean"]),
    (
        "org/springframework/beans/factory/ObjectFactory",
        &["getObject", "getIfAvailable", "getIfUnique"],
    ),
];

pub fn async_enabled(program: &Program) -> bool {
    program
        .index
        .project_classes()
        .iter()
        .any(|node| node.class.annotation(ENABLE).is_some())
}

/// The executor `@Async` names for the method (`default` when it names none), when Spring's proxy would run it
/// apart: the annotation is on the method or the class, or on one they inherit from.
fn asynchronous(program: &Program, owner: &Loaded, method: &Method) -> Option<String> {
    if method.access & (ACC_STATIC | ACC_PRIVATE | ACC_FINAL) != 0 || &*method.name == "<init>" {
        return None;
    }
    let ancestors = program.index.ancestors(&owner.class.name);
    let headers: Vec<_> = ancestors
        .order
        .iter()
        .filter_map(|kind| program.index.library(kind))
        .collect();
    let classes = headers.iter().filter_map(|header| header.class());
    let same = |other: &&Method| other.name == method.name && other.desc == method.desc;
    let inherited = classes
        .clone()
        .filter_map(|class| class.methods.iter().find(same)?.annotation(ASYNC));
    let on_class = std::iter::once(&owner.class)
        .chain(classes)
        .filter_map(|class| class.annotation(ASYNC));
    let annotation = method
        .annotation(ASYNC)
        .into_iter()
        .chain(inherited)
        .chain(on_class)
        .next()?;
    let named = annotations::strings(Some(annotation), "value")
        .into_iter()
        .find(|name| !name.is_empty());
    Some(named.unwrap_or_else(|| "default".to_string()))
}

/// The `@Async` bodies the call runs: the declared method, or every implementation of an abstract one.
fn bodies(program: &Program, call: &Call) -> Vec<(String, String)> {
    let (owner, name, desc) = (&call.target.owner, &call.target.name, &call.target.desc);
    let Some((declaring, method)) = program.declaration(owner, name, desc) else {
        return Vec::new();
    };
    let one = |declaring: &Loaded, method: usize| {
        let executor = asynchronous(program, declaring, declaring.method(method))?;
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

fn outermost(class: &str) -> &str {
    class.split('$').next().unwrap_or(class)
}

/// Whether the call reaches the object's own proxy. It does not on `this`, nor on an object the code makes. Where
/// the receiver could be `this` by another route (the same class, or a function object's body) only a field the
/// code did not make itself is taken to hold the proxy.
pub(crate) fn proxied(program: &Program, call: &Call) -> bool {
    let flow = &call.flow;
    if !flow.analyzed() {
        return false;
    }
    let reference = flow.call(call.index).is_none();
    let value = match reference {
        true => flow.operands(call.index).first().copied(),
        false => flow.receiver(call.index),
    };
    let receiver = Origins::new(flow).identity(value);
    let own = flow.def().access & ACC_STATIC == 0 && receiver.parameters.contains(0);
    if value.is_none() || own || handles::holds_made(program, flow, value, Made::Here) {
        return false;
    }
    let (caller, target) = (outermost(flow.owner_name()), outermost(&call.target.owner));
    let related = program.index.is_subtype(caller, target) || program.index.is_subtype(target, caller);
    let body = flow.def().name.contains("lambda$") || program.anonymous(flow.owner_name());
    let injected = |at: &u32| {
        let at = *at as usize;
        let named = |name: &str| !name.starts_with("this$") && !name.starts_with("val$");
        if flow.call(at).is_some_and(|call| handles::listed(program, BEANS, call)) {
            return true;
        }
        flow.is(at, GETFIELD) && flow.field(at).is_some_and(|field| named(&field.name))
    };
    !(related || body) || matches!(receiver.terminals.items(), [one] if injected(one))
}

pub fn detached(program: &Program, pools: &Pools, call: &Call) -> Option<Vec<Start>> {
    let bodies = bodies(program, call);
    if bodies.is_empty() || !proxied(program, call) {
        return None;
    }
    let (flow, at) = (&call.flow, call.index);
    let handle = object_name(descriptor::returns(&call.target.desc)).is_some();
    let (returned, waited) = handles::outcome(program, flow, at, handle);
    let start = |(executor, task): (String, String)| {
        let pool = pools.asynchronous(&executor);
        Start {
            returned,
            waited,
            pool,
            ..Start::new("async", executor, task)
        }
    };
    let apart: Vec<Start> = bodies
        .into_iter()
        .map(start)
        .filter(|start| start.pool.size != Size::Inline)
        .collect();
    (!apart.is_empty()).then_some(apart)
}

/// The `@Async` listeners that surely get the published event and do not wait for the commit.
pub(super) fn listening(program: &Program, pools: &Pools, events: &Events, call: &Call) -> Vec<Start> {
    if !async_enabled(program) || program.index.is_project(&call.target.owner) {
        return Vec::new();
    }
    let at_once = events
        .receiving(program, call)
        .filter(|listener| !listener.deferred && !listener.conditional);
    let apart = at_once.filter_map(|listener| {
        let (owner, method) = (&listener.owner.class.name, listener.owner.method(listener.method));
        let executor = asynchronous(program, &listener.owner, method)?;
        let pool = pools.asynchronous(&executor);
        let task = program::key(owner, &method.name, &method.desc);
        (pool.size != Size::Inline).then(|| Start {
            pool,
            ..Start::new("listener", executor, task)
        })
    });
    apart.collect()
}

/// What publishing the event starts: its `@Async` listeners, and what its other listeners start.
pub(super) fn published(program: &Program, summaries: &Summaries, known: &Known, call: &Call, label: &str) -> Sum {
    let mut found = Sum::default();
    let waited = handles::holds(program, &call.flow);
    for listener in known.events.receiving(program, call) {
        let (owner, method) = (&listener.owner.class.name, listener.owner.method(listener.method));
        let handler = summaries::label(owner, &method.name, &method.desc);
        let apart = asynchronous(program, &listener.owner, method)
            .map(|executor| (known.pools.asynchronous(&executor), executor))
            .filter(|(pool, _)| pool.size != Size::Inline);
        let inner = match apart {
            Some((pool, executor)) => {
                let task = program::key(owner, &method.name, &method.desc);
                started(
                    vec![Start {
                        pool,
                        ..Start::new("listener", executor, task)
                    }],
                    &handler,
                )
            }
            None => {
                let mut inner = summaries.of(program, owner, &method.name, &method.desc);
                for (_, path) in &mut inner.0 {
                    *path = Rc::new(std::iter::once(handler.clone()).chain(path.iter().cloned()).collect());
                }
                inner
            }
        };
        for (kind, path) in inner.0 {
            let Some(mut start) = Start::decode(&kind) else {
                continue;
            };
            (start.returned, start.waited) = (false, start.waited || waited);
            let kind = start.encode();
            if !found.contains(&kind) {
                let full = std::iter::once(label.to_string()).chain(path.iter().cloned()).collect();
                found.0.push((kind, Rc::new(full)));
            }
        }
    }
    found
}
