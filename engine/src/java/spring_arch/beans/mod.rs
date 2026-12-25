//! `beans/Lifetimes.java`, rule `spring-scope-capture`: a singleton bean (a component, or a `@Bean` method's
//! product) that has a request, session, websocket, step or job scoped bean injected without a proxy, so it keeps
//! the first one for its whole life. Every bean that could fill the injection point must be such a bean, and none
//! may be the singleton itself. `@Lazy` points and providers (`ObjectProvider`, `ObjectFactory`, `Provider`) are
//! skipped; `Optional`, collections, maps and arrays are looked through to the bean type they hold.
mod injected;
mod lifetimes;
mod scope;

use super::web::declared_methods;
use super::world::ACC_ANNOTATION;
use super::{Classes, Found, add, utf16_order};
use crate::java::types::compiled::{Annotation, CompiledClass, CompiledMethod, Value};
pub(super) use injected::{INJECTION_MARKERS, descriptor_name};
use injected::{Injected, captured_types};
pub(super) use lifetimes::{per_use_beans, singletons};
use scope::{BeanScope, Lifetime, Scopes, UNRESOLVED_PROXY, enum_name};
use std::collections::{BTreeSet, HashMap};

const SCOPE_CAPTURE: &str = "spring-scope-capture";
const COMPONENT: &str = "org.springframework.stereotype.Component";
const BEAN: &str = "org.springframework.context.annotation.Bean";
const COMPONENT_SCAN: &str = "org.springframework.context.annotation.ComponentScan";
const COMPONENT_SCANS: &str = "org.springframework.context.annotation.ComponentScans";
const ACC_INTERFACE: u16 = 0x0200;
const ACC_ABSTRACT: u16 = 0x0400;
const NO_PROXY: &str = "NO";
const OBJECT: &str = "java.lang.Object";

/// A bean: its type (a component's class, a `@Bean` method's raw return type) and scope.
struct Bean {
    kind: String,
    scope: BeanScope,
}

pub fn check(classes: &Classes, sink: &mut Vec<Found>) {
    let scopes = Scopes::new(classes);
    let scan_proxy = component_scan_proxy(classes, &scopes);
    let mut beans = Vec::new();
    for (name, class) in &classes.main {
        if is_component(classes, class) {
            beans.push(Bean {
                kind: name.clone(),
                scope: scopes.of(&class.annotation_values, &scan_proxy),
            });
        }
        for method in bean_methods(classes, class) {
            beans.push(Bean {
                kind: raw_return(&method.descriptor),
                scope: scopes.of(&method.annotation_values, NO_PROXY),
            });
        }
    }
    let mut verdicts = HashMap::new();
    for (name, class) in &classes.main {
        if is_component(classes, class) && scopes.of(&class.annotation_values, &scan_proxy).is_singleton() {
            for found in injected::component(&scopes, name, class) {
                report(classes, name, "", &found, &beans, &mut verdicts, sink);
            }
        }
        for method in bean_methods(classes, class) {
            if scopes.of(&method.annotation_values, NO_PROXY).is_singleton() {
                let prefix = format!("{}:", method.name);
                for found in injected::parameters(&scopes, name, method) {
                    report(classes, name, &prefix, &found, &beans, &mut verdicts, sink);
                }
            }
        }
    }
}

fn bean_methods<'a>(classes: &'a Classes, class: &'a CompiledClass) -> impl Iterator<Item = &'a CompiledMethod> {
    declared_methods(class).filter(|method| classes.meta_in(&method.annotations, BEAN))
}

fn is_component(classes: &Classes, class: &CompiledClass) -> bool {
    classes.meta_in(&class.annotations, COMPONENT)
        && class.access & (ACC_INTERFACE | ACC_ANNOTATION | ACC_ABSTRACT) == 0
}

/// `componentScanProxy`: the one `scopedProxy` the project's component scans set, `NO` when none sets one, and
/// unresolved (`DEFAULT`) when they disagree.
fn component_scan_proxy(classes: &Classes, scopes: &Scopes) -> String {
    let mut modes = BTreeSet::new();
    for class in classes.main.values() {
        for scan in class.annotation_values.iter().flat_map(component_scans) {
            let mode = enum_name(scopes.get(scan, "scopedProxy").as_ref()).to_string();
            if mode != UNRESOLVED_PROXY {
                modes.insert(mode);
            }
        }
    }
    match modes.len() {
        0 => NO_PROXY.to_string(),
        1 => modes.into_iter().next().unwrap_or_default(),
        _ => UNRESOLVED_PROXY.to_string(),
    }
}

fn component_scans(annotation: &Annotation) -> Vec<&Annotation> {
    if annotation.name == COMPONENT_SCAN {
        return vec![annotation];
    }
    if annotation.name != COMPONENT_SCANS {
        return Vec::new();
    }
    match annotation
        .elements
        .iter()
        .find(|(name, _)| name == "value")
        .map(|(_, value)| value)
    {
        Some(Value::Array(values)) => values
            .iter()
            .filter_map(|value| {
                if let Value::Annotation(nested) = value {
                    Some(&**nested)
                } else {
                    None
                }
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `getRawReturnType().getName()` of a method descriptor.
fn raw_return(descriptor: &str) -> String {
    let returned = descriptor.rsplit_once(')').map_or(descriptor, |(_, returned)| returned);
    injected::descriptor_name(returned)
}

/// The short scopes of the beans that could fill a point asking for `wanted`, sorted, when all candidates are
/// short-lived without a proxy; worked out once per type.
type Verdicts = HashMap<String, Option<Vec<(String, String)>>>;

fn report(
    classes: &Classes,
    consumer: &str,
    prefix: &str,
    found: &Injected,
    beans: &[Bean],
    verdicts: &mut Verdicts,
    sink: &mut Vec<Found>,
) {
    for wanted in captured_types(classes, found) {
        let verdict = verdicts
            .entry(wanted.clone())
            .or_insert_with(|| short_candidates(classes, beans, &wanted));
        let Some(candidates) = verdict else { continue };
        if candidates.iter().all(|(kind, _)| kind != consumer) {
            let scope = candidates
                .iter()
                .map(|(_, scope)| scope.as_str())
                .min_by(|a, b| utf16_order(a, b))
                .unwrap_or_default();
            add(
                sink,
                classes,
                SCOPE_CAPTURE,
                consumer,
                &format!("{prefix}{scope}:{wanted}"),
            );
        }
    }
}

fn short_candidates(classes: &Classes, beans: &[Bean], wanted: &str) -> Option<Vec<(String, String)>> {
    let candidates: Vec<&Bean> = beans
        .iter()
        .filter(|bean| is_assignable(classes, &bean.kind, wanted))
        .collect();
    let short = !candidates.is_empty() && candidates.iter().all(|bean| bean.scope.lifetime == Lifetime::Short);
    short.then(|| {
        candidates
            .iter()
            .map(|bean| (bean.kind.clone(), bean.scope.name.clone()))
            .collect()
    })
}

/// `isAssignableTo`: an interface reaches `Object` only through a generic superclass, which ArchUnit gives an
/// interface with a `Signature` attribute.
pub(super) fn is_assignable(classes: &Classes, kind: &str, wanted: &str) -> bool {
    if wanted == OBJECT {
        if let Some(class) = classes.class(kind).filter(|class| class.access & ACC_INTERFACE != 0) {
            return class.signature.is_some();
        }
    }
    classes.assignable(kind, wanted)
}
