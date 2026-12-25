//! `state/RequestState.java`, rule `spring-request-state`: request data (a handler's arguments, a request object,
//! the request or security context holder) stored into state that outlives the request: a field of a singleton
//! bean, an enum or a Kotlin object, or a static field. Each method body goes through a frame analysis
//! (`interpreter.rs`, `flows.rs`); per-method summaries (`summaries.rs`) carry the data across calls.
//!
//! Set-up code (constructors aside, the `context::lifecycle` init annotations, `afterPropertiesSet`, its start-up
//! methods) is not a source, nor is a handler mapped under an admin path (`evidence`). A field that is injected,
//! that holds a per-use bean no singleton fills, or that holds meters or throttles by key is not reported. A store
//! into an object a static singleton holds reports only when request data picks its key (`flow::SINGLETON`).
mod evidence;
mod flow;
mod flows;
mod interpreter;
mod library;
mod summaries;

use super::super::bytecode::descriptor;
use super::super::context::lifecycle::{INIT_ANNOTATIONS, REQUEST_ANNOTATIONS, STARTUP_METHODS};
use super::beans::{self, INJECTION_MARKERS};
use super::web::{declared_methods, parameter_annotations};
use super::{Classes, Found, add, utf16_order};
use crate::java::types::compiled::{CompiledClass, CompiledField, CompiledMethod};
use flow::{ARG, MethodFlow, SOURCE, id};
use flows::Flows;
use library::Library;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::rc::Rc;
use summaries::Summaries;

const REQUEST_STATE: &str = "spring-request-state";
/// What the web layer calls per request besides the request mappings of `context::lifecycle`. A message broker's
/// listener is not a request (#4224).
const OTHER_HANDLERS: [&str; 4] = [
    "org.springframework.messaging.simp.annotation.SubscribeMapping",
    "org.springframework.web.bind.annotation.ModelAttribute",
    "org.springframework.web.bind.annotation.InitBinder",
    "org.springframework.web.bind.annotation.ExceptionHandler",
];
const PARAMETERS: [&str; 15] = [
    "org.springframework.web.bind.annotation.RequestParam",
    "org.springframework.web.bind.annotation.PathVariable",
    "org.springframework.web.bind.annotation.RequestBody",
    "org.springframework.web.bind.annotation.RequestHeader",
    "org.springframework.web.bind.annotation.CookieValue",
    "org.springframework.web.bind.annotation.RequestPart",
    "org.springframework.web.bind.annotation.MatrixVariable",
    "org.springframework.web.bind.annotation.RequestAttribute",
    "org.springframework.web.bind.annotation.SessionAttribute",
    "org.springframework.web.bind.annotation.ModelAttribute",
    "org.springframework.messaging.handler.annotation.Payload",
    "org.springframework.messaging.handler.annotation.Header",
    "org.springframework.messaging.handler.annotation.Headers",
    "org.springframework.messaging.handler.annotation.DestinationVariable",
    "org.springframework.graphql.data.method.annotation.Argument",
];
const CONTINUATION: &str = "kotlin.coroutines.Continuation";
const ACC_STATIC: u16 = 0x0008;
const ACC_ENUM: u16 = 0x4000;

fn dotted(internal: &str) -> String {
    internal.replace('/', ".")
}

pub fn check(classes: &Classes, sink: &mut Vec<Found>) {
    let shared = beans::singletons(classes);
    let stateful: HashSet<String> = classes
        .main
        .iter()
        .filter(|(name, class)| {
            class.access & ACC_ENUM != 0
                || is_object(name, class)
                || shared.iter().any(|bean| classes.assignable(bean, name))
        })
        .map(|(name, _)| name.replace('.', "/"))
        .collect();
    let mut analysed = Flows::new(classes, &stateful);
    let mut flows: Vec<Rc<MethodFlow>> = Vec::new();
    let mut declared: Vec<Option<&CompiledMethod>> = Vec::new();
    for key in analysed.keys.clone() {
        let Some(flow) = analysed.of(&key) else { continue };
        let method = classes
            .main
            .get(&dotted(&flow.owner))
            .and_then(|class| java_method(class, &flow.name, &flow.desc));
        flow.holds_state.set(stateful.contains(&flow.owner));
        let set_up = method.is_some_and(|method| {
            INIT_ANNOTATIONS
                .iter()
                .any(|marker| classes.meta_in(&method.annotations, marker))
        });
        flow.sets_up
            .set(flow.name.starts_with('<') || flow.name == "afterPropertiesSet" || set_up);
        flows.push(flow);
        declared.push(method);
    }
    let summaries = Summaries::new(&flows, &analysed);
    let mut reported: BTreeMap<(String, String), String> = BTreeMap::new();
    for (flow, method) in flows.iter().zip(&declared) {
        let admin = method
            .is_some_and(|method| evidence::admin_only(classes, &declarations(classes, &dotted(&flow.owner), method)));
        if (flow.sets_up.get() && flow.name != "<init>") || starts_up(classes, flow) || admin {
            continue;
        }
        for (source, written) in sources(classes, flow, *method, &analysed.library) {
            for found in summaries.reach(flow, id(source)).sinks {
                let used = format!("{}:{written}", found.op);
                let kept = reported
                    .entry((found.owner, found.field))
                    .or_insert_with(|| used.clone());
                if utf16_order(&used, kept).is_lt() {
                    *kept = used;
                }
            }
        }
    }
    let per_use = beans::per_use_beans(classes);
    for ((owner, field), used) in reported {
        let owner = dotted(&owner);
        let held = field_of(classes, &owner, &field);
        let injected = held.as_ref().is_some_and(|held| {
            INJECTION_MARKERS
                .iter()
                .any(|marker| classes.meta_in(&held.annotations, marker))
        });
        let meters = held.as_ref().is_some_and(|held| evidence::holds_meters(classes, held));
        if !injected && !meters && !held.is_some_and(|held| holds_per_use_bean(classes, &held, &per_use, &shared)) {
            add(sink, classes, REQUEST_STATE, &owner, &format!("{field}:{used}"));
        }
    }
}

fn starts_up(classes: &Classes, flow: &MethodFlow) -> bool {
    let owner = dotted(&flow.owner);
    let parameters = descriptor::argument_count(&flow.desc);
    classes.main.contains_key(&owner)
        && flow.instance
        && STARTUP_METHODS
            .iter()
            .any(|(hook, name, count)| *name == flow.name && *count == parameters && classes.assignable(&owner, hook))
}

/// A Kotlin `object`: a static `INSTANCE` field of the class's own type.
fn is_object(name: &str, class: &CompiledClass) -> bool {
    let own = format!("L{};", name.replace('.', "/"));
    class
        .fields
        .iter()
        .any(|field| field.name == "INSTANCE" && field.access & ACC_STATIC != 0 && field.descriptor == own)
}

fn holds_per_use_bean(
    classes: &Classes,
    field: &CompiledField,
    per_use: &BTreeSet<String>,
    shared: &BTreeSet<String>,
) -> bool {
    let kind = beans::descriptor_name(&field.descriptor);
    per_use.iter().any(|bean| beans::is_assignable(classes, bean, &kind))
        && !shared.iter().any(|bean| beans::is_assignable(classes, bean, &kind))
}

/// The supertypes ArchUnit walks for `getAllFields` and the inherited declarations: the superclasses nearest
/// first, then every interface of the class and its superclasses.
fn supertypes(classes: &Classes, name: &str) -> Vec<String> {
    let mut chain = Vec::new();
    let mut current = classes.class(name).and_then(|class| class.superclass.clone());
    while let Some(parent) = current.filter(|parent| !chain.contains(parent) && parent != name) {
        current = classes.class(&parent).and_then(|class| class.superclass.clone());
        chain.push(parent);
    }
    let mut interfaces: Vec<String> = Vec::new();
    let mut pending: Vec<String> = std::iter::once(name.to_string()).chain(chain.iter().cloned()).collect();
    pending.reverse();
    while let Some(current) = pending.pop() {
        for interface in classes
            .class(&current)
            .map(|class| class.interfaces.clone())
            .unwrap_or_default()
        {
            if !interfaces.contains(&interface) {
                interfaces.push(interface.clone());
                pending.push(interface);
            }
        }
    }
    chain.extend(interfaces);
    chain
}

/// `getAllFields` searched by name: the class's own fields, then its supertypes'.
fn field_of(classes: &Classes, owner: &str, name: &str) -> Option<CompiledField> {
    std::iter::once(owner.to_string())
        .chain(supertypes(classes, owner))
        .find_map(|kind| {
            classes
                .class(&kind)?
                .fields
                .iter()
                .find(|field| field.name == name)
                .cloned()
        })
}

/// `javaMethod`: the first of ArchUnit's methods of the class with the name and parameter types.
fn java_method<'c>(class: &'c CompiledClass, name: &str, desc: &str) -> Option<&'c CompiledMethod> {
    let parameters = descriptor::parameters(desc);
    declared_methods(class)
        .find(|method| method.name == name && descriptor::parameters(&method.descriptor) == parameters)
}

/// `declarations`: the method and the methods of its class's supertypes with the same name and parameter types, each
/// with the binary name of its class.
fn declarations<'c>(
    classes: &'c Classes,
    owner: &str,
    method: &'c CompiledMethod,
) -> Vec<(String, &'c CompiledMethod)> {
    let mut found = vec![(owner.to_string(), method)];
    let parameters = descriptor::parameters(&method.descriptor);
    for supertype in supertypes(classes, owner) {
        let Some(class) = classes.class(&supertype) else {
            continue;
        };
        let same = declared_methods(class).filter(|candidate| {
            candidate.name == method.name && descriptor::parameters(&candidate.descriptor) == parameters
        });
        found.extend(same.map(|candidate| (supertype.clone(), candidate)));
    }
    found
}

/// `sources`: the request data a method reads, by its id in the flow (`arg:<n>` or `source:<holder call>`) and as
/// the finding writes it.
fn sources(
    classes: &Classes,
    flow: &MethodFlow,
    method: Option<&CompiledMethod>,
    library: &Library,
) -> BTreeMap<String, String> {
    let mut sources = BTreeMap::new();
    let declarations = method
        .map(|method| declarations(classes, &dotted(&flow.owner), method))
        .unwrap_or_default();
    let handler = declarations.iter().any(|(_, found)| {
        REQUEST_ANNOTATIONS
            .iter()
            .chain(&OTHER_HANDLERS)
            .any(|marker| classes.meta_in(&found.annotations, marker))
    });
    let first = usize::from(flow.instance);
    for (index, argument) in descriptor::arguments(&flow.desc).into_iter().enumerate() {
        let class_name = beans::descriptor_name(argument);
        let request = argument.starts_with('L') && library.is_request(&class_name);
        let annotated = declarations.iter().any(|(_, found)| {
            index < descriptor::argument_count(&found.descriptor)
                && parameter_annotations(found, index).iter().any(|name| {
                    PARAMETERS
                        .iter()
                        .any(|marker| classes.meta_in(std::slice::from_ref(name), marker))
                })
        });
        if (handler || request || annotated) && class_name != CONTINUATION {
            let simple = flow.owner.rsplit('/').next().unwrap_or(&flow.owner);
            let simple = simple.rsplit('$').next().unwrap_or(simple);
            let name = flow.argument_names.get(index + first).map_or("", String::as_str);
            sources.insert(
                format!("{ARG}{}", index + first),
                format!("{simple}.{}({name})", flow.name),
            );
        }
    }
    for source in &flow.sources {
        sources.insert(source.to_string(), source[SOURCE.len()..].to_string());
    }
    sources
}
