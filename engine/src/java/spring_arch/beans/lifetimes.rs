//! `Lifetimes.singletons` and `Lifetimes.perUseBeans` for the request-state rule: the classes that live as one shared
//! instance (singleton components, servlet components, singleton `@Import`ed classes, singleton `@Bean` products
//! with the run's classes their method builds that are of the product's type, and the products' subclasses) and the
//! beans made per use. A class the method builds of another type (a per-request value its lambda makes) is not one.
use super::super::Classes;
use super::super::web::Code;
use super::scope::Scopes;
use super::{NO_PROXY, bean_methods, component_scan_proxy, is_component, raw_return};
use crate::java::types::compiled::Value;
use std::collections::{BTreeSet, HashMap};

const IMPORT: &str = "org.springframework.context.annotation.Import";
const SERVLET_COMPONENTS: [&str; 6] = [
    "jakarta.servlet.annotation.WebFilter",
    "jakarta.servlet.annotation.WebServlet",
    "jakarta.servlet.annotation.WebListener",
    "javax.servlet.annotation.WebFilter",
    "javax.servlet.annotation.WebServlet",
    "javax.servlet.annotation.WebListener",
];

/// The run's classes by the class they extend or implement.
fn children(classes: &Classes) -> HashMap<&str, Vec<&str>> {
    let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
    for (name, class) in &classes.main {
        for parent in class.superclass.iter().chain(&class.interfaces) {
            children.entry(parent.as_str()).or_default().push(name.as_str());
        }
    }
    children
}

/// ArchUnit's `getAllSubclasses`: the run's classes that extend or implement a class, directly or not.
fn subclasses<'c>(children: &HashMap<&str, Vec<&'c str>>, of: &str) -> BTreeSet<&'c str> {
    let mut found = BTreeSet::new();
    let mut pending = vec![of];
    while let Some(current) = pending.pop() {
        for child in children.get(current).into_iter().flatten() {
            if found.insert(*child) {
                pending.push(child);
            }
        }
    }
    found
}

pub fn singletons(classes: &Classes) -> BTreeSet<String> {
    let scopes = Scopes::new(classes);
    let scan_proxy = component_scan_proxy(classes, &scopes);
    let mut code: Option<Code> = None;
    let children = children(classes);
    let mut found = BTreeSet::new();
    for (name, class) in &classes.main {
        if is_component(classes, class) && scopes.of(&class.annotation_values, &scan_proxy).is_singleton() {
            found.insert(name.clone());
        }
        if SERVLET_COMPONENTS
            .iter()
            .any(|servlet| class.annotations.iter().any(|found| found == servlet))
        {
            found.insert(name.clone());
        }
        for import in class
            .annotation_values
            .iter()
            .filter(|annotation| annotation.name == IMPORT)
        {
            let Some((_, Value::Array(imported))) = import.elements.iter().find(|(element, _)| element == "value")
            else {
                continue;
            };
            for bean in imported.iter().filter_map(|value| {
                if let Value::Class(bean) = value {
                    Some(bean)
                } else {
                    None
                }
            }) {
                let Some(imported) = classes.main.get(bean) else {
                    continue;
                };
                if !is_component(classes, imported) && scopes.of(&imported.annotation_values, NO_PROXY).is_singleton() {
                    found.insert(bean.clone());
                }
            }
        }
        for method in bean_methods(classes, class) {
            if !scopes.of(&method.annotation_values, NO_PROXY).is_singleton() {
                continue;
            }
            let made = raw_return(&method.descriptor);
            found.insert(made.clone());
            let code = code.get_or_insert_with(|| Code::read(classes));
            let key = (name.clone(), method.name.clone(), method.descriptor.clone());
            for call in code
                .unit(&key)
                .map_or(&[][..], |unit| unit.constructor_calls.as_slice())
            {
                if classes
                    .main
                    .get(&call.owner)
                    .is_some_and(|built| !is_component(classes, built))
                    && classes.assignable(&call.owner, &made)
                {
                    found.insert(call.owner.clone());
                }
            }
            if classes.main.contains_key(&made) {
                for subclass in subclasses(&children, &made) {
                    if classes
                        .main
                        .get(subclass)
                        .is_some_and(|class| !is_component(classes, class))
                    {
                        found.insert(subclass.to_string());
                    }
                }
            }
        }
    }
    found
}

pub fn per_use_beans(classes: &Classes) -> BTreeSet<String> {
    let scopes = Scopes::new(classes);
    let scan_proxy = component_scan_proxy(classes, &scopes);
    let mut found = BTreeSet::new();
    for (name, class) in &classes.main {
        if is_component(classes, class) && !scopes.of(&class.annotation_values, &scan_proxy).is_singleton() {
            found.insert(name.clone());
        }
        for method in bean_methods(classes, class) {
            if !scopes.of(&method.annotation_values, NO_PROXY).is_singleton() {
                found.insert(raw_return(&method.descriptor));
            }
        }
    }
    found
}
