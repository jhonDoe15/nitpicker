//! `tests/TestRules.java`: rule `spring-test-placement` (a concrete unit-test class that starts a Spring context
//! through its own annotations or a superclass's) and rule `spring-no-dirties-context` (`@DirtiesContext` on a test
//! method, or on a test class that does not both close its context once and own that context).
use super::world::{self, ACC_ANNOTATION};
use super::{Classes, Found};
use crate::java::types::compiled::{CompiledClass, Value};
use std::collections::{HashMap, HashSet};

const PLACEMENT: &str = "spring-test-placement";
const DIRTIES_CONTEXT: &str = "spring-no-dirties-context";
const NESTED: &str = "org.junit.jupiter.api.Nested";
const TEST_ANNOTATIONS: [&str; 9] = [
    "org.junit.Test",
    "org.junit.jupiter.api.Test",
    "org.junit.jupiter.api.TestTemplate",
    "org.junit.jupiter.api.TestFactory",
    "org.junit.jupiter.api.RepeatedTest",
    "org.junit.jupiter.params.ParameterizedTest",
    "org.testng.annotations.Test",
    "net.jqwik.api.Property",
    "com.tngtech.archunit.junit.ArchTest",
];
const DIRTIES: &str = "org.springframework.test.annotation.DirtiesContext";
const EXTEND_WITH: &str = "org.junit.jupiter.api.extension.ExtendWith";
const ACC_INTERFACE: u16 = 0x0200;
const ACC_ABSTRACT: u16 = 0x0400;
const CONTEXT_ANNOTATIONS: [&str; 4] = [
    "org.springframework.test.context.BootstrapWith",
    "org.springframework.test.context.ContextConfiguration",
    "org.springframework.test.context.junit.jupiter.SpringJUnitConfig",
    "org.testcontainers.junit.jupiter.Testcontainers",
];
const OWN_CONFIGURATIONS: [&str; 2] = [
    "org.springframework.context.annotation.Configuration",
    "org.springframework.boot.test.context.TestConfiguration",
];
const REPLACED_BEANS: [&str; 4] = [
    "org.springframework.test.context.bean.override.mockito.MockitoBean",
    "org.springframework.test.context.bean.override.mockito.MockitoSpyBean",
    "org.springframework.boot.test.mock.mockito.MockBean",
    "org.springframework.boot.test.mock.mockito.SpyBean",
];
const DYNAMIC_PROPERTIES: &str = "org.springframework.test.context.DynamicPropertySource";

/// The classes of one group of test directories, as ArchRules imports each group on its own.
pub type TestClasses = HashMap<String, CompiledClass>;

pub fn check(classes: &Classes, unit: &TestClasses, other: &TestClasses, sink: &mut Vec<Found>) {
    let holders = nested_holders(classes, unit);
    for (name, class) in unit {
        if is_concrete_class(class)
            && !is_fixture(classes, unit, &holders, (name, class))
            && starts_context(classes, unit, name)
        {
            add(sink, classes, unit, PLACEMENT, name);
        }
    }
    for tests in [unit, other] {
        for (name, class) in tests {
            if dirties_context(classes, tests, name, class) {
                add(sink, classes, tests, DIRTIES_CONTEXT, name);
            }
        }
    }
}

/// The classes a `@Nested` class of the group is declared in.
fn nested_holders<'a>(classes: &Classes, tests: &'a TestClasses) -> HashSet<&'a str> {
    tests
        .values()
        .filter_map(|nested| Some((nested.outer.as_deref()?, &nested.annotations)))
        .filter(|(_, annotations)| classes.meta_in(annotations, NESTED))
        .map(|(outer, _)| outer)
        .collect()
}

fn is_fixture<'a>(
    classes: &'a Classes,
    tests: &'a TestClasses,
    holders: &HashSet<&str>,
    (name, class): (&'a str, &'a CompiledClass),
) -> bool {
    class.outer.is_some()
        && !classes.meta_in(&class.annotations, NESTED)
        && !has_tests(classes, tests, holders, (name, class))
}

/// Test methods or fields of the class, its superclasses or interfaces, or a `@Nested` class inside one of them.
fn has_tests<'a>(
    classes: &'a Classes,
    tests: &'a TestClasses,
    holders: &HashSet<&str>,
    start: (&'a str, &'a CompiledClass),
) -> bool {
    let mut pending = vec![start];
    let mut seen = HashSet::new();
    while let Some((name, class)) = pending.pop() {
        let nests_tests = holders.contains(name) && tests.contains_key(name);
        if declares_tests(classes, class) || nests_tests {
            return true;
        }
        let parents = class.superclass.iter().chain(&class.interfaces);
        pending.extend(
            parents
                .filter(|next| seen.insert((*next).clone()))
                .filter_map(|next| Some((next.as_str(), lookup(classes, tests, next)?))),
        );
    }
    false
}

fn declares_tests(classes: &Classes, class: &CompiledClass) -> bool {
    let is_test = |annotations| TEST_ANNOTATIONS.iter().any(|test| classes.meta_in(annotations, test));
    is_test(&class.annotations)
        || world::methods(class).any(|method| is_test(&method.annotations))
        || class.fields.iter().any(|field| is_test(&field.annotations))
}

/// `Found.add` for a test class: the outermost class around it, looked up in its group first, with that class's
/// source file.
fn add(sink: &mut Vec<Found>, classes: &Classes, tests: &TestClasses, rule: &'static str, origin: &str) {
    let mut owner = origin.to_string();
    let mut seen = HashSet::new();
    while let Some(outer) = lookup(classes, tests, &owner)
        .and_then(|class| class.outer.clone())
        .filter(|_| seen.insert(owner.clone()))
    {
        owner = outer;
    }
    let file_name = lookup(classes, tests, &owner)
        .and_then(|class| class.source_file.clone())
        .unwrap_or_default();
    sink.push(Found {
        rule,
        class_name: owner,
        file_name,
        detail: String::new(),
    });
}

fn lookup<'a>(classes: &'a Classes, tests: &'a TestClasses, name: &str) -> Option<&'a CompiledClass> {
    tests.get(name).or_else(|| classes.class(name))
}

/// Not an annotation, not an interface, not abstract (a nested class has the modifiers of its `InnerClasses` entry).
fn is_concrete_class(class: &CompiledClass) -> bool {
    class.access & (ACC_ANNOTATION | ACC_INTERFACE) == 0 && class.nested.unwrap_or(class.access) & ACC_ABSTRACT == 0
}

/// The class or one of its resolved superclasses declares a Spring test context.
fn starts_context(classes: &Classes, tests: &TestClasses, name: &str) -> bool {
    let mut current = lookup(classes, tests, name);
    let mut seen = HashSet::new();
    while let Some(class) = current {
        if declares_context(classes, class) {
            return true;
        }
        current = class
            .superclass
            .as_deref()
            .filter(|next| seen.insert(next.to_string()))
            .and_then(|next| lookup(classes, tests, next));
    }
    false
}

fn declares_context(classes: &Classes, class: &CompiledClass) -> bool {
    CONTEXT_ANNOTATIONS
        .iter()
        .any(|annotation| classes.meta_in(&class.annotations, annotation))
        || extends_with_spring(class)
}

/// A direct `@ExtendWith` whose `value` names a class with `SpringExtension` in its name, as ArchRules matches the
/// printed value (a repeated `@ExtendWith` sits in its container and does not count).
fn extends_with_spring(class: &CompiledClass) -> bool {
    class
        .annotation_values
        .iter()
        .filter(|annotation| annotation.name == EXTEND_WITH)
        .any(|annotation| {
            annotation
                .elements
                .iter()
                .any(|(element, value)| element == "value" && mentions(value, "SpringExtension"))
        })
}

fn mentions(value: &Value, text: &str) -> bool {
    match value {
        Value::Class(name) | Value::Text(name) => name.contains(text),
        Value::Array(items) => items.iter().any(|item| mentions(item, text)),
        _ => false,
    }
}

fn dirties_context(classes: &Classes, tests: &TestClasses, name: &str, class: &CompiledClass) -> bool {
    let on_method = world::methods(class).any(|method| classes.meta_in(&method.annotations, DIRTIES));
    on_method
        || (classes.meta_in(&class.annotations, DIRTIES)
            && !(closes_once(class) && owns_context(classes, tests, name, class)))
}

/// A direct `@DirtiesContext` whose class mode is not one of the per-method modes.
fn closes_once(class: &CompiledClass) -> bool {
    class
        .annotation_values
        .iter()
        .find(|annotation| annotation.name == DIRTIES)
        .is_some_and(|annotation| {
            !annotation.elements.iter().any(|(element, value)| {
                element == "classMode" && matches!(value, Value::Enum(_, mode) if mode.contains("EACH_TEST_METHOD"))
            })
        })
}

/// The test brings its own context: a configuration class inside it, a replaced bean field or a dynamic property
/// method.
fn owns_context(classes: &Classes, tests: &TestClasses, name: &str, class: &CompiledClass) -> bool {
    let nested_configuration = tests.values().any(|nested| {
        nested.outer.as_deref() == Some(name)
            && OWN_CONFIGURATIONS
                .iter()
                .any(|annotation| classes.meta_in(&nested.annotations, annotation))
    });
    nested_configuration
        || class.fields.iter().any(|field| {
            REPLACED_BEANS
                .iter()
                .any(|annotation| classes.meta_in(&field.annotations, annotation))
        })
        || world::methods(class).any(|method| classes.meta_in(&method.annotations, DYNAMIC_PROPERTIES))
}
