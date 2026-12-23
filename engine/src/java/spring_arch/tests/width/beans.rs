use super::app::App;
use crate::java::spring_arch::signature::JType;
use crate::java::spring_arch::{world, Classes};
use crate::java::types::compiled::{CompiledClass, CompiledMethod};
use std::collections::BTreeSet;

const AUTOWIRED: [&str; 3] = [
    "org.springframework.beans.factory.annotation.Autowired",
    "jakarta.inject.Inject",
    "javax.inject.Inject",
];
const INERT: [&str; 11] = [
    "java.",
    "kotlin.",
    "lombok.",
    "io.swagger.",
    "jakarta.validation.",
    "javax.validation.",
    "org.jspecify.",
    "org.jetbrains.annotations.",
    "org.springframework.lang.",
    "org.springframework.stereotype.",
    "org.springframework.web.bind.annotation.",
];
const SECURED: [&str; 3] = [
    "org.springframework.security.access.prepost.",
    "org.springframework.security.access.annotation.",
    "jakarta.annotation.security.",
];
pub(super) const VALIDATED: &str = "org.springframework.validation.annotation.Validated";
const TRANSACTIONAL: [&str; 2] = [
    "org.springframework.transaction.annotation.Transactional",
    "jakarta.transaction.Transactional",
];
const TRANSACTION_APIS: [&str; 2] = ["org.springframework.transaction.", "jakarta.transaction."];
const ACC_STATIC: u16 = 0x0008;
const ACC_FINAL: u16 = 0x0010;
const ACC_SYNTHETIC: u16 = 0x1000;

pub(super) fn closure(
    app: &App,
    injected: &[String],
    mocked: &[String],
) -> Option<BTreeSet<String>> {
    let mut found = BTreeSet::new();
    let mut pending: Vec<String> = injected.to_vec();
    while let Some(wanted) = pending.pop() {
        if mocked
            .iter()
            .any(|mock| app.classes.assignable(mock, &wanted))
        {
            continue;
        }
        let name = app.only_component(&wanted)?;
        if found.contains(&name) {
            continue;
        }
        pending.extend(dependencies(app, &name)?);
        found.insert(name);
    }
    (!found.is_empty()).then_some(found)
}

fn dependencies(app: &App, name: &str) -> Option<Vec<String>> {
    let mut found = Vec::new();
    let mut current = name.to_string();
    let mut seen = BTreeSet::new();
    let mut constructor_read = false;
    while current != "java.lang.Object" {
        if !seen.insert(current.clone()) {
            return None;
        }
        let class = app.classes.main.get(&current)?;
        if !inert_type(app, class) || !contracts_inert(app, class) {
            return None;
        }
        let mut injected = Vec::new();
        if !constructor_read {
            injected.extend(constructor_parameters(class)?);
            constructor_read = true;
        }
        for field in &class.fields {
            if field
                .annotations
                .iter()
                .any(|annotation| AUTOWIRED.contains(&annotation.as_str()))
            {
                injected.push(plain(world::field_type(field))?);
            }
        }
        if !stateless(class, &injected) {
            return None;
        }
        found.extend(injected);
        current = class.superclass.clone()?;
    }
    Some(found)
}

fn stateless(class: &CompiledClass, injected: &[String]) -> bool {
    class.fields.iter().all(|field| {
        if field.access & ACC_STATIC != 0 {
            return field.access & ACC_FINAL != 0;
        }
        field
            .annotations
            .iter()
            .any(|annotation| AUTOWIRED.contains(&annotation.as_str()))
            || (field.access & ACC_FINAL != 0
                && plain(world::field_type(field)).is_some_and(|kind| injected.contains(&kind)))
    })
}

fn contracts_inert(app: &App, class: &CompiledClass) -> bool {
    let mut pending = class.interfaces.clone();
    let mut seen = BTreeSet::new();
    while let Some(name) = pending.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        match app.classes.main.get(&name) {
            Some(own) if inert_type(app, own) => pending.extend(own.interfaces.clone()),
            Some(_) => return false,
            None if name.starts_with("java.") || name.starts_with("kotlin.") => {}
            None => return false,
        }
    }
    true
}

fn inert_type(app: &App, class: &CompiledClass) -> bool {
    let inert = |annotation: &String| {
        AUTOWIRED.contains(&annotation.as_str())
            || annotation == VALIDATED
            || TRANSACTIONAL.contains(&annotation.as_str())
            || INERT.iter().any(|prefix| annotation.starts_with(prefix))
            || (app.method_security_off
                && SECURED.iter().any(|prefix| annotation.starts_with(prefix)))
    };
    class.annotations.iter().all(inert)
        && class
            .fields
            .iter()
            .flat_map(|field| &field.annotations)
            .all(inert)
        && class.methods.iter().all(|method| {
            method.annotations.iter().all(inert)
                && method
                    .parameter_attributes
                    .iter()
                    .flatten()
                    .flatten()
                    .all(|annotation| inert(&annotation.name))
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
    world::method_types(only).1.into_iter().map(plain).collect()
}

fn plain(kind: JType) -> Option<String> {
    match kind {
        JType::Class(name, arguments) if arguments.is_empty() => Some(name),
        _ => None,
    }
}

pub(super) fn is_component(classes: &Classes, class: &CompiledClass) -> bool {
    class.access & 0x0600 == 0
        && classes.meta_in(
            &class.annotations,
            "org.springframework.stereotype.Component",
        )
        && !classes.meta_in(
            &class.annotations,
            "org.springframework.stereotype.Repository",
        )
}

pub(super) fn asks_for_validation(app: &App, names: &BTreeSet<String>) -> bool {
    names.iter().any(|name| {
        let mut current = Some(name.clone());
        while let Some(class) = current.and_then(|name| app.classes.main.get(&name)) {
            let types = class
                .interfaces
                .iter()
                .filter_map(|name| app.classes.main.get(name));
            if std::iter::once(class).chain(types).any(|found| {
                found
                    .annotations
                    .iter()
                    .any(|annotation| annotation == VALIDATED)
            }) {
                return true;
            }
            current = class.superclass.clone();
        }
        false
    })
}

pub(super) fn reads_transactions(class: &CompiledClass) -> bool {
    class
        .methods
        .iter()
        .flat_map(|method| &method.calls)
        .any(|call| {
            TRANSACTION_APIS
                .iter()
                .any(|api| call.owner.starts_with(api))
        })
}
