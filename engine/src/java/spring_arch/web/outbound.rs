//! `web/Outbound.java`: the methods whose `ResponseEntity` or `HttpEntity` belongs to a call the class sends, not to a
//! response it writes.
use super::super::world;
use super::super::Classes;
use crate::java::types::compiled::{Call, CompiledClass, CompiledMethod, Value};
use std::collections::HashSet;

const CLIENTS: [&str; 7] = [
    "org.springframework.web.client.RestOperations",
    "org.springframework.web.client.RestTemplate",
    "org.springframework.web.client.RestClient",
    "org.springframework.web.reactive.function.client.WebClient",
    "org.springframework.web.reactive.function.client.ClientResponse",
    "org.springframework.web.reactive.function.client.ExchangeFunction",
    "org.springframework.web.service.invoker.HttpExchangeAdapter",
];
const ENTITIES: [&str; 3] = ["org/springframework/http/ResponseEntity", "org/springframework/http/HttpEntity", "org/springframework/http/RequestEntity"];
const KOTLIN_EXTENSIONS: &str = "ExtensionsKt";
const FALLBACK: &str = "fallbackMethod";
const RECOVER: &str = "org.springframework.retry.annotation.Recover";

/// What a method of the class must reach to count as part of an outbound call.
#[derive(Clone, Copy, PartialEq)]
pub enum Sends {
    /// Any call on a client: an `HttpEntity` is handed over as a plain `Object` too.
    Request,
    /// A call that takes or returns an entity.
    Entity,
}

fn is_client(classes: &Classes, owner: &str) -> bool {
    let outer = owner.split_once('$').map_or(owner, |(outer, _)| outer);
    let extended = outer.strip_suffix(KOTLIN_EXTENSIONS).unwrap_or(outer);
    CLIENTS.iter().any(|client| extended == *client || classes.assignable(outer, client))
}

fn handles_entity(call: &Call) -> bool {
    let name = call.name.strip_prefix("await").unwrap_or(&call.name);
    name.contains("Entity") || name.to_ascii_lowercase().starts_with("exchange") || name == "execute" || call.descriptor.contains("Lorg/springframework/http/ResponseEntity;")
}

fn targets(method: &CompiledMethod) -> impl Iterator<Item = &Call> {
    method.calls.iter().chain(&method.handles)
}

fn sends(classes: &Classes, method: &CompiledMethod, kind: Sends) -> bool {
    targets(method).any(|call| is_client(classes, &call.owner) && (kind == Sends::Request || handles_entity(call)))
}

/// Whether a method makes an object of another class of the same file that sends, as an anonymous callback does.
fn hands_over(classes: &Classes, name: &str, method: &CompiledMethod, kind: Sends) -> bool {
    targets(method).filter(|call| call.name == "<init>" && call.owner != name).any(|call| {
        classes.main.get(&call.owner).is_some_and(|made| {
            classes.outermost(&call.owner) == classes.outermost(name) && world::code_units(made).any(|inner| sends(classes, inner, kind))
        })
    })
}

fn names_fallback(from: &CompiledMethod, to: &CompiledMethod) -> bool {
    from.annotation_values.iter().flat_map(|annotation| &annotation.elements).any(|(element, value)| element == FALLBACK && *value == Value::Text(to.name.clone()))
}

fn runs(name: &str, from: &CompiledMethod, to: &CompiledMethod) -> bool {
    targets(from).any(|call| call.owner == name && call.name == to.name && call.descriptor == to.descriptor) || names_fallback(from, to)
}

fn closure(size: usize, start: &HashSet<usize>, next: impl Fn(usize, usize) -> bool) -> HashSet<usize> {
    let mut found = start.clone();
    let mut pending: Vec<usize> = start.iter().copied().collect();
    while let Some(at) = pending.pop() {
        pending.extend((0..size).filter(|other| next(at, *other) && found.insert(*other)));
    }
    found
}

/// Whether what a method takes or gives back may be an entity: its signature names one, or it is a lambda's body, whose
/// generic types javac does not keep.
fn passes_entity(method: &CompiledMethod) -> bool {
    let signature = method.signature.as_deref().unwrap_or(&method.descriptor);
    method.access & world::ACC_SYNTHETIC != 0 || ENTITIES.iter().any(|entity| signature.contains(entity))
}

/// The methods of the class that send, those that get an entity from them, those all of these call and what stands in
/// when one fails.
pub fn outbound<'c>(classes: &Classes, name: &str, class: &'c CompiledClass, kind: Sends) -> Vec<&'c CompiledMethod> {
    let methods: Vec<&CompiledMethod> = world::code_units(class).collect();
    let senders: HashSet<usize> =
        (0..methods.len()).filter(|at| sends(classes, methods[*at], kind) || hands_over(classes, name, methods[*at], kind)).collect();
    if senders.is_empty() {
        return Vec::new();
    }
    let callers = closure(methods.len(), &senders, |at, other| passes_entity(methods[at]) && runs(name, methods[other], methods[at]));
    let called = closure(methods.len(), &callers, |at, other| runs(name, methods[at], methods[other]));
    let recovers = |at: usize| methods[at].annotations.iter().any(|annotation| annotation == RECOVER);
    (0..methods.len()).filter(|at| called.contains(at) || recovers(*at)).map(|at| methods[at]).collect()
}

pub fn is_outbound(classes: &Classes, name: &str, class: &CompiledClass, method: &CompiledMethod, kind: Sends) -> bool {
    outbound(classes, name, class, kind).iter().any(|found| std::ptr::eq(*found, method))
}
