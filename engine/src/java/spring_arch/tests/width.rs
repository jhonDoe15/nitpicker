mod app;
mod beans;

use super::{is_concrete_class, lookup, TestClasses, REPLACED_BEANS, TEST_ANNOTATIONS};
use crate::java::spring_arch::signature::{self, JType};
use crate::java::spring_arch::{world, Classes, Found};
use crate::java::types::compiled::{Annotation, CompiledClass, Value};
use app::App;
use std::collections::BTreeSet;
use std::path::PathBuf;

const RULE: &str = "spring-test-context-too-wide";
const BOOT_TEST: &str = "org.springframework.boot.test.context.SpringBootTest";
const CONTEXT_CONFIGURATION: &str = "org.springframework.test.context.ContextConfiguration";
const SPRING_CONFIG: &str = "org.springframework.test.context.junit.jupiter.SpringJUnitConfig";
const WEB_APP: &str = "org.springframework.test.context.web.WebAppConfiguration";
const AUTOWIRED: [&str; 3] = [
    "org.springframework.beans.factory.annotation.Autowired",
    "jakarta.inject.Inject",
    "javax.inject.Inject",
];
const PLAIN: [&str; 4] = ["org.junit.", "org.mockito.", "kotlin.", "java.lang."];
const EXTENSIONS: &str = "org.junit.jupiter.api.extension.";
const SECURITY_USERS: &str = "org.springframework.security.test.context.support.With";
const SERVERLESS: [&str; 2] = ["MOCK", "NONE"];

pub(super) fn check(
    classes: &Classes,
    unit: &TestClasses,
    other: &TestClasses,
    test_dirs: &[PathBuf],
    sink: &mut Vec<Found>,
) {
    let Some(app) = App::read(classes, [unit, other], test_dirs) else {
        return;
    };
    for tests in [unit, other] {
        for (name, class) in tests {
            let extended = [unit, other]
                .into_iter()
                .flat_map(|group| group.values())
                .any(|sub| sub.superclass.as_deref() == Some(name));
            if !is_concrete_class(class) || class.outer.is_some() || extended {
                continue;
            }
            if let Some(named) = needed(&app, tests, name) {
                let file_name = class.source_file.clone().unwrap_or_default();
                sink.push(Found {
                    rule: RULE,
                    class_name: name.clone(),
                    file_name,
                    detail: named,
                });
            }
        }
    }
}

#[derive(Default)]
struct Asked {
    boot: bool,
    injected: Vec<String>,
    mocked: Vec<String>,
}

fn needed(app: &App, tests: &TestClasses, name: &str) -> Option<String> {
    let classes = app.classes;
    if tests
        .values()
        .any(|nested| nested.outer.as_deref() == Some(name))
    {
        return None;
    }
    let mut asked = Asked::default();
    let mut current = name.to_string();
    let mut seen = BTreeSet::new();
    while current != "java.lang.Object" {
        if !seen.insert(current.clone()) {
            return None;
        }
        let class = lookup(classes, tests, &current)?;
        read(classes, tests, class, &mut asked)?;
        current = class.superclass.clone()?;
    }
    if !asked.boot || asked.injected.is_empty() {
        return None;
    }
    let closure = beans::closure(app, &asked.injected, &asked.mocked)?;
    if closure.iter().any(|bean| app.advises(bean)) {
        return None;
    }
    let observed = closure.iter().filter_map(|bean| classes.main.get(bean));
    if observed
        .chain(lookup(classes, tests, name))
        .any(beans::reads_transactions)
    {
        return None;
    }
    let mut simple: Vec<String> = closure
        .iter()
        .map(|bean| bean.rsplit('.').next().unwrap_or(bean).replace('$', "."))
        .collect();
    if beans::asks_for_validation(app, &closure) {
        simple.push("ValidationAutoConfiguration".to_string());
    }
    Some(simple.join(", "))
}

fn read(
    classes: &Classes,
    tests: &TestClasses,
    class: &CompiledClass,
    asked: &mut Asked,
) -> Option<()> {
    for annotation in &class.annotation_values {
        match annotation.name.as_str() {
            BOOT_TEST if starts_no_server(annotation) => asked.boot = true,
            CONTEXT_CONFIGURATION | SPRING_CONFIG
                if names_empty_configurations(classes, tests, annotation) => {}
            WEB_APP => {}
            name if is_plain(name) || extends_without_context(annotation) => {}
            _ => return None,
        }
    }
    for field in &class.fields {
        let mut injected = false;
        let mut mocked = false;
        for annotation in &field.annotation_values {
            let name = annotation.name.as_str();
            if AUTOWIRED.contains(&name) {
                injected = true;
            } else if REPLACED_BEANS.contains(&name)
                && !name.ends_with("SpyBean")
                && annotation.elements.is_empty()
            {
                mocked = true;
            } else if !is_plain(name) || name.starts_with(EXTENSIONS) {
                return None;
            }
        }
        if injected || mocked {
            let JType::Class(kind, arguments) = world::field_type(field) else {
                return None;
            };
            if !arguments.is_empty() {
                return None;
            }
            if mocked {
                &mut asked.mocked
            } else {
                &mut asked.injected
            }
            .push(kind);
        }
    }
    for method in &class.methods {
        let test = TEST_ANNOTATIONS
            .iter()
            .any(|test| method.annotations.iter().any(|found| found == test));
        let loads_context_only = test && method.calls.is_empty() && method.accesses.is_empty();
        let takes_beans = method
            .parameter_attributes
            .iter()
            .flatten()
            .flatten()
            .any(|found| !is_plain(&found.name));
        let constructs_from_context =
            method.name == "<init>" && !method.descriptor.starts_with("()");
        let other = method
            .annotations
            .iter()
            .any(|found| !is_plain(found) && !found.starts_with(SECURITY_USERS));
        if loads_context_only || takes_beans || constructs_from_context || other {
            return None;
        }
    }
    Some(())
}

fn takes_only_values(descriptor: &str) -> bool {
    signature::method(descriptor).is_some_and(|method| {
        method.arguments.iter().all(|kind| match kind {
            JType::Primitive(_) => true,
            JType::Class(name, _) => name.starts_with("java."),
            _ => false,
        })
    })
}

fn is_plain(annotation: &str) -> bool {
    PLAIN.iter().any(|prefix| annotation.starts_with(prefix)) && !is_extension(annotation)
}

fn is_extension(annotation: &str) -> bool {
    annotation.starts_with(EXTENSIONS)
}

fn extends_without_context(annotation: &Annotation) -> bool {
    annotation.name == super::EXTEND_WITH
        && annotation.elements.iter().all(|(_, value)| {
            super::mentions(value, "SpringExtension") || super::mentions(value, "MockitoExtension")
        })
}

fn starts_no_server(annotation: &Annotation) -> bool {
    annotation.elements.iter().all(|(element, value)| {
        element == "webEnvironment"
            && matches!(value, Value::Enum(_, mode) if SERVERLESS.contains(&mode.as_str()))
    })
}

fn names_empty_configurations(
    classes: &Classes,
    tests: &TestClasses,
    annotation: &Annotation,
) -> bool {
    annotation.elements.iter().all(|(element, value)| {
        let Value::Array(items) = value else { return false };
        (element == "classes" || element == "value")
            && items.iter().all(|item| {
                matches!(item, Value::Class(name) if lookup(classes, tests, name).is_some_and(declares_nothing))
            })
    })
}

fn declares_nothing(class: &CompiledClass) -> bool {
    class.fields.is_empty()
        && class.superclass.as_deref() == Some("java.lang.Object")
        && class.interfaces.is_empty()
        && class.members.is_empty()
        && class
            .annotations
            .iter()
            .all(|found| found.ends_with(".TestConfiguration") || is_plain(found))
        && world::methods(class).all(|method| method.annotations.is_empty())
}
