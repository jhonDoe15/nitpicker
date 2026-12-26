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
use super::{Classes, Report, utf16_order};
use crate::java::types::compiled::{Annotation, CompiledClass, CompiledMethod, Value};
pub(super) use injected::{INJECTION_MARKERS, descriptor_name};
use injected::{Injected, captured_types};
pub(super) use lifetimes::{children, per_use_beans, singletons, subclasses};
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

/// The scopes of the run's beans: how each is looked up, and the proxy mode the component scans give.
struct Lives<'a> {
    scopes: Scopes<'a>,
    scan_proxy: String,
}

impl<'a> Lives<'a> {
    fn new(classes: &'a Classes) -> Lives<'a> {
        let scopes = Scopes::new(classes);
        Lives {
            scan_proxy: component_scan_proxy(classes, &scopes),
            scopes,
        }
    }

    /// The scope of a class that is a component.
    fn of_component(&self, class: &CompiledClass) -> Option<BeanScope> {
        is_component(self.scopes.classes, class).then(|| self.scopes.of(&class.annotation_values, &self.scan_proxy))
    }

    /// The scope of what a `@Bean` method makes, or of a class that a component scan does not find.
    fn of_product(&self, annotations: &[Annotation]) -> BeanScope {
        self.scopes.of(annotations, NO_PROXY)
    }
}

/// A bean: its type (a component's class, a `@Bean` method's raw return type) and scope.
struct Bean {
    kind: String,
    scope: BeanScope,
}

pub fn check(report: &mut Report) {
    let classes = report.classes;
    let lives = Lives::new(classes);
    let mut captures = Captures {
        beans: beans(classes, &lives),
        verdicts: HashMap::new(),
        report,
    };
    for (name, class) in &classes.main {
        if lives.of_component(class).is_some_and(|scope| scope.is_singleton()) {
            captures.check(name, "", &injected::component(&lives.scopes, name, class));
        }
        for method in bean_methods(classes, class) {
            if lives.of_product(&method.annotation_values).is_singleton() {
                let points = injected::parameters(&lives.scopes, name, method);
                captures.check(name, &format!("{}:", method.name), &points);
            }
        }
    }
}

fn beans(classes: &Classes, lives: &Lives) -> Vec<Bean> {
    let mut beans = Vec::new();
    for (name, class) in &classes.main {
        beans.extend(lives.of_component(class).map(|scope| Bean {
            kind: name.clone(),
            scope,
        }));
        beans.extend(bean_methods(classes, class).map(|method| Bean {
            kind: raw_return(&method.descriptor),
            scope: lives.of_product(&method.annotation_values),
        }));
    }
    beans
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
    let annotations = classes.main.values().flat_map(|class| &class.annotation_values);
    let modes: BTreeSet<String> = annotations
        .flat_map(component_scans)
        .map(|scan| enum_name(scopes.get(scan, "scopedProxy").as_ref()).to_string())
        .filter(|mode| mode != UNRESOLVED_PROXY)
        .collect();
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

struct Captures<'r, 'a> {
    beans: Vec<Bean>,
    verdicts: Verdicts,
    report: &'r mut Report<'a>,
}

impl Captures<'_, '_> {
    fn check(&mut self, consumer: &str, prefix: &str, points: &[Injected]) {
        let classes = self.report.classes;
        for wanted in points.iter().flat_map(|point| captured_types(classes, point)) {
            let beans = &self.beans;
            let verdict = self
                .verdicts
                .entry(wanted.clone())
                .or_insert_with(|| short_candidates(classes, beans, &wanted));
            let Some(candidates) = verdict
                .as_ref()
                .filter(|found| found.iter().all(|(kind, _)| kind != consumer))
            else {
                continue;
            };
            let scope = candidates
                .iter()
                .map(|(_, scope)| scope.as_str())
                .min_by(|a, b| utf16_order(a, b))
                .unwrap_or_default();
            self.report
                .add(SCOPE_CAPTURE, consumer, &format!("{prefix}{scope}:{wanted}"));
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
    if wanted == OBJECT
        && let Some(class) = classes.class(kind).filter(|class| class.access & ACC_INTERFACE != 0)
    {
        return class.signature.is_some();
    }
    classes.assignable(kind, wanted)
}
