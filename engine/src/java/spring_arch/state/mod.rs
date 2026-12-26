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
use super::super::context::lifecycle::{INIT_ANNOTATIONS, STARTUP_METHODS};
use super::beans::{self, INJECTION_MARKERS};
use super::web::declared_methods;
use super::{Classes, Report, utf16_order};
use crate::java::types::compiled::{CompiledClass, CompiledField, CompiledMethod};
use evidence::sources::sources;
use flow::{MethodFlow, id};
use flows::Flows;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::rc::Rc;
use summaries::{Reach, Summaries};

const REQUEST_STATE: &str = "spring-request-state";
const ACC_STATIC: u16 = 0x0008;
const ACC_ENUM: u16 = 0x4000;

fn dotted(internal: &str) -> String {
    internal.replace('/', ".")
}

pub fn check(report: &mut Report) {
    let classes = report.classes;
    let shared = beans::singletons(classes);
    let stateful = stateful(classes, &shared);
    let mut analysed = Flows::new(classes, &stateful);
    let methods = methods(&mut analysed, &stateful);
    let flows: Vec<Rc<MethodFlow>> = methods.iter().map(|(flow, _)| flow.clone()).collect();
    let summaries = Summaries::new(&flows, &analysed);
    let mut reached = Fields::new();
    for (flow, method) in &methods {
        if runs_per_request(classes, flow, *method) {
            for (source, written) in sources(flow, *method, &analysed.library) {
                add_fields(&mut reached, summaries.reach(flow, id(source)), &written);
            }
        }
    }
    let beans = Beans {
        per_use: beans::per_use_beans(classes),
        shared,
    };
    for ((owner, field), used) in reached {
        let owner = dotted(&owner);
        let held = field_of(classes, &owner, &field);
        if !held.is_some_and(|held| is_managed(classes, &held) || beans.is_per_use(classes, &held)) {
            report.add(REQUEST_STATE, &owner, &format!("{field}:{used}"));
        }
    }
}

/// The classes whose fields outlive a request: enums, Kotlin objects and singleton beans, by internal name.
fn stateful(classes: &Classes, shared: &BTreeSet<String>) -> HashSet<String> {
    let mut stateful = HashSet::new();
    for (name, class) in &classes.main {
        if class.access & ACC_ENUM != 0
            || is_object(name, class)
            || shared.iter().any(|bean| classes.assignable(bean, name))
        {
            stateful.insert(name.replace('.', "/"));
        }
    }
    stateful
}

type AnalysedMethod<'a> = (Rc<MethodFlow>, Option<&'a CompiledMethod>);

fn methods<'a>(analysed: &mut Flows<'a>, stateful: &HashSet<String>) -> Vec<AnalysedMethod<'a>> {
    let classes = analysed.classes;
    let mut methods = Vec::new();
    for key in analysed.keys.clone() {
        let Some(flow) = analysed.of(&key) else { continue };
        let class = classes.main.get(&dotted(&flow.owner));
        let method = class.and_then(|class| java_method(class, &flow.name, &flow.desc));
        let initializes = method.is_some_and(|method| carries(classes, &method.annotations, INIT_ANNOTATIONS));
        flow.holds_state.set(stateful.contains(&flow.owner));
        flow.sets_up
            .set(flow.name.starts_with('<') || flow.name == "afterPropertiesSet" || initializes);
        methods.push((flow, method));
    }
    methods
}

fn carries(classes: &Classes, annotations: &[String], markers: &[&str]) -> bool {
    markers.iter().any(|marker| classes.meta_in(annotations, marker))
}

fn runs_per_request(classes: &Classes, flow: &MethodFlow, method: Option<&CompiledMethod>) -> bool {
    let set_up = flow.sets_up.get() && flow.name != "<init>";
    !set_up
        && !starts_up(classes, flow)
        && !method
            .is_some_and(|method| evidence::admin_only(classes, &declarations(classes, &dotted(&flow.owner), method)))
}

/// The fields request data reaches, by class and name, each with the first of its uses in the report's order.
type Fields = BTreeMap<(String, String), String>;

fn add_fields(fields: &mut Fields, reach: Reach, written: &str) {
    for found in reach.sinks {
        let used = format!("{}:{written}", found.op);
        let kept = fields.entry((found.owner, found.field)).or_insert_with(|| used.clone());
        if utf16_order(&used, kept).is_lt() {
            *kept = used;
        }
    }
}

/// A field Spring injects, or one that holds meters or throttles by key.
fn is_managed(classes: &Classes, field: &CompiledField) -> bool {
    carries(classes, &field.annotations, &INJECTION_MARKERS) || evidence::holds_meters(classes, field)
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

/// The beans made anew for each use, and the ones that all users share.
struct Beans {
    per_use: BTreeSet<String>,
    shared: BTreeSet<String>,
}

impl Beans {
    fn is_per_use(&self, classes: &Classes, field: &CompiledField) -> bool {
        let kind = beans::descriptor_name(&field.descriptor);
        let fits = |beans: &BTreeSet<String>| beans.iter().any(|bean| beans::is_assignable(classes, bean, &kind));
        fits(&self.per_use) && !fits(&self.shared)
    }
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
        let class = classes.class(&current);
        for interface in class.into_iter().flat_map(|class| &class.interfaces) {
            if !interfaces.contains(interface) {
                interfaces.push(interface.clone());
                pending.push(interface.clone());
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
