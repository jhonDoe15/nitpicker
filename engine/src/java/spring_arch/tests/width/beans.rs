use crate::java::spring_arch::signature::JType;
use crate::java::spring_arch::{world, Classes};
use crate::java::types::compiled::{Annotation, CompiledClass, CompiledMethod, Value};
use std::collections::BTreeSet;

const COMPONENT: &str = "org.springframework.stereotype.Component";
const REPOSITORY: &str = "org.springframework.stereotype.Repository";
const ASPECT: &str = "org.aspectj.lang.annotation.Aspect";
const POST_PROCESSOR: &str = "PostProcessor";
const CONTEXT_AWARE: &str = "org.springframework.context.ApplicationContextAware";
const BEAN: &str = "org.springframework.context.annotation.Bean";
const ADVICE: &str = "org.aspectj.lang.annotation.";
const OUTSIDE_VALUES: [&str; 8] = [
    "org.springframework.beans.factory.annotation.Value",
    "org.springframework.beans.factory.annotation.Qualifier",
    "org.springframework.boot.context.properties.ConfigurationProperties",
    "org.springframework.context.event.EventListener",
    "org.springframework.scheduling.annotation.Scheduled",
    "jakarta.annotation.",
    "javax.annotation.PostConstruct",
    "javax.annotation.Resource",
];
const AUTOWIRED: [&str; 3] = [
    "org.springframework.beans.factory.annotation.Autowired",
    "jakarta.inject.Inject",
    "javax.inject.Inject",
];
const ACC_INTERFACE: u16 = 0x0200;
const ACC_ABSTRACT: u16 = 0x0400;
const ACC_SYNTHETIC: u16 = 0x1000;

pub(super) fn advised(classes: &Classes) -> Option<Vec<String>> {
    let mut found = Vec::new();
    for class in classes.main.values() {
        if class
            .interfaces
            .iter()
            .any(|interface| interface.ends_with(POST_PROCESSOR) || interface == CONTEXT_AWARE)
        {
            return None;
        }
        if !class
            .annotations
            .iter()
            .any(|annotation| annotation == ASPECT)
        {
            continue;
        }
        for annotation in class
            .methods
            .iter()
            .flat_map(|method| &method.annotation_values)
        {
            if annotation.name.starts_with(ADVICE) {
                found.push(stereotype(annotation)?);
            }
        }
    }
    Some(found)
}

fn stereotype(advice: &Annotation) -> Option<String> {
    let text = advice
        .elements
        .iter()
        .find_map(|(element, value)| match value {
            Value::Text(text) if element == "value" || element == "pointcut" => Some(text),
            _ => None,
        })?;
    let name = text.strip_prefix("within(@")?.strip_suffix(" *)")?;
    name.chars()
        .all(|letter| letter.is_alphanumeric() || "._$".contains(letter))
        .then(|| name.to_string())
}

pub(super) fn closure(
    classes: &Classes,
    injected: &[String],
    mocked: &[String],
) -> Option<BTreeSet<String>> {
    let mut found = BTreeSet::new();
    let mut pending: Vec<String> = injected.to_vec();
    while let Some(wanted) = pending.pop() {
        if mocked.iter().any(|mock| classes.assignable(mock, &wanted)) {
            continue;
        }
        if declared_by_method(classes, &wanted) {
            return None;
        }
        let name = component(classes, &wanted)?;
        if found.contains(&name) {
            continue;
        }
        pending.extend(dependencies(classes, &name)?);
        found.insert(name);
    }
    (!found.is_empty()).then_some(found)
}

fn declared_by_method(classes: &Classes, wanted: &str) -> bool {
    classes.main.values().flat_map(|class| &class.methods).any(|method| {
        method.annotations.iter().any(|annotation| annotation == BEAN)
            && matches!(world::method_types(method).2, JType::Class(returned, _) if classes.assignable(&returned, wanted))
    })
}

fn is_component(classes: &Classes, class: &CompiledClass) -> bool {
    class.access & (ACC_INTERFACE | ACC_ABSTRACT) == 0
        && classes.meta_in(&class.annotations, COMPONENT)
        && !classes.meta_in(&class.annotations, REPOSITORY)
}

fn component(classes: &Classes, wanted: &str) -> Option<String> {
    let own = classes.main.get(wanted)?;
    if own.access & (ACC_INTERFACE | ACC_ABSTRACT) == 0 {
        return is_component(classes, own).then(|| wanted.to_string());
    }
    let mut implementers = classes
        .main
        .iter()
        .filter(|(name, class)| is_component(classes, class) && classes.assignable(name, wanted));
    let only = implementers.next()?.0.clone();
    implementers.next().is_none().then_some(only)
}

fn dependencies(classes: &Classes, name: &str) -> Option<Vec<String>> {
    let mut found = Vec::new();
    let mut current = name.to_string();
    let mut seen = BTreeSet::new();
    let mut constructor_read = false;
    while current != "java.lang.Object" {
        if !seen.insert(current.clone()) {
            return None;
        }
        let class = classes.main.get(&current)?;
        if reads_outside(&class.annotations)
            || class.interfaces.iter().any(|interface| {
                interface.starts_with("org.springframework.")
                    && !classes.main.contains_key(interface)
            })
        {
            return None;
        }
        for field in &class.fields {
            if field
                .annotations
                .iter()
                .any(|annotation| reads_outside(std::slice::from_ref(annotation)))
            {
                return None;
            }
            if field
                .annotations
                .iter()
                .any(|annotation| AUTOWIRED.contains(&annotation.as_str()))
            {
                found.push(plain(world::field_type(field))?);
            }
        }
        for method in &class.methods {
            let injects = method
                .annotations
                .iter()
                .any(|annotation| AUTOWIRED.contains(&annotation.as_str()));
            if reads_outside(&method.annotations) || (injects && method.name != "<init>") {
                return None;
            }
        }
        if !constructor_read {
            found.extend(constructor_parameters(class)?);
            constructor_read = true;
        }
        current = class.superclass.clone()?;
    }
    Some(found)
}

fn reads_outside(annotations: &[String]) -> bool {
    annotations.iter().any(|annotation| {
        OUTSIDE_VALUES
            .iter()
            .any(|outside| annotation.starts_with(outside))
    })
}

fn constructor_parameters(class: &CompiledClass) -> Option<Vec<String>> {
    let declared: Vec<&CompiledMethod> = class
        .methods
        .iter()
        .filter(|method| method.name == "<init>" && method.access & ACC_SYNTHETIC == 0)
        .collect();
    let [only] = declared.as_slice() else {
        return None;
    };
    if only
        .parameter_attributes
        .iter()
        .flatten()
        .flatten()
        .any(|annotation| reads_outside(std::slice::from_ref(&annotation.name)))
    {
        return None;
    }
    world::method_types(only).1.into_iter().map(plain).collect()
}

fn plain(kind: JType) -> Option<String> {
    match kind {
        JType::Class(name, arguments) if arguments.is_empty() => Some(name),
        _ => None,
    }
}
