use super::super::TestClasses;
use super::beans::is_component;
use crate::java::spring_arch::signature::JType;
use crate::java::spring_arch::{world, Classes};
use crate::java::types::compiled::{Annotation, CompiledClass, Value};
use std::path::{Path, PathBuf};

const ASPECT: &str = "org.aspectj.lang.annotation.Aspect";
const ADVICE: &str = "org.aspectj.lang.annotation.";
const BEAN: &str = "org.springframework.context.annotation.Bean";
const TEST_CONFIGURATION: &str = "org.springframework.boot.test.context.TestConfiguration";
const CONDITION: &str = "org.springframework.boot.autoconfigure.condition.ConditionalOnProperty";
const REWRITERS: [&str; 4] = [
    "org.springframework.beans.factory.config.BeanPostProcessor",
    "org.springframework.beans.factory.config.BeanFactoryPostProcessor",
    "org.springframework.context.ApplicationContextAware",
    "org.springframework.beans.factory.BeanFactoryAware",
];
const METHOD_SECURITY: [&str; 3] = [
    "org.springframework.security.config.annotation.method.configuration.EnableMethodSecurity",
    "org.springframework.security.config.annotation.method.configuration.EnableGlobalMethodSecurity",
    "org.springframework.security.config.annotation.method.configuration.EnableReactiveMethodSecurity",
];

pub(super) struct App<'a> {
    pub classes: &'a Classes,
    groups: [&'a TestClasses; 2],
    advised: Vec<String>,
    pub method_security_off: bool,
}

impl<'a> App<'a> {
    pub fn read(
        classes: &'a Classes,
        groups: [&'a TestClasses; 2],
        test_dirs: &[PathBuf],
    ) -> Option<Self> {
        let mut advised = Vec::new();
        for (name, class) in classes.main.iter().chain(groups.into_iter().flatten()) {
            let rewrites = REWRITERS
                .iter()
                .any(|rewriter| classes.assignable(name, rewriter))
                || class
                    .interfaces
                    .iter()
                    .any(|interface| interface.ends_with("PostProcessor"));
            if rewrites {
                return None;
            }
            if class
                .annotations
                .iter()
                .any(|annotation| annotation == ASPECT)
            {
                for annotation in class
                    .methods
                    .iter()
                    .flat_map(|method| &method.annotation_values)
                {
                    if annotation.name.starts_with(ADVICE) {
                        advised.push(stereotype(annotation)?);
                    }
                }
            }
        }
        let method_security_off = method_security_off(classes, test_dirs);
        Some(App {
            classes,
            groups,
            advised,
            method_security_off,
        })
    }

    pub fn advises(&self, class: &str) -> bool {
        self.advised
            .iter()
            .any(|stereotype| self.classes.meta_annotated(class, stereotype))
    }

    fn everything(&self) -> impl Iterator<Item = (&String, &CompiledClass)> {
        self.classes
            .main
            .iter()
            .chain(self.groups.into_iter().flatten())
    }

    pub fn only_component(&self, wanted: &str) -> Option<String> {
        self.classes.main.get(wanted)?;
        let by_method = self.everything().flat_map(|(_, class)| &class.methods).any(|method| {
            method.annotations.iter().any(|annotation| annotation == BEAN)
                && matches!(world::method_types(method).2, JType::Class(made, _) if self.classes.assignable(&made, wanted))
        });
        if by_method {
            return None;
        }
        let mut components = self.everything().filter(|(name, class)| {
            is_component(self.classes, class)
                && !class
                    .annotations
                    .iter()
                    .any(|annotation| annotation == TEST_CONFIGURATION)
                && self.classes.assignable(name, wanted)
        });
        let only = components.next()?.0.clone();
        (components.next().is_none() && self.classes.main.contains_key(&only)).then_some(only)
    }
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

fn method_security_off(classes: &Classes, test_dirs: &[PathBuf]) -> bool {
    let mut switches = Vec::new();
    for class in classes.main.values() {
        if !class
            .annotations
            .iter()
            .any(|annotation| METHOD_SECURITY.contains(&annotation.as_str()))
        {
            continue;
        }
        let Some(property) = class
            .annotation_values
            .iter()
            .find(|annotation| annotation.name == CONDITION)
            .and_then(switch)
        else {
            return false;
        };
        switches.push(property);
    }
    if switches.is_empty() {
        return true;
    }
    let dirs: Vec<&PathBuf> = classes.main_dirs.iter().chain(test_dirs).collect();
    settings(&dirs).is_some_and(|lines| {
        switches.iter().all(|property| {
            !lines
                .iter()
                .any(|(name, value)| name == property && value != "false")
        })
    })
}

fn switch(condition: &Annotation) -> Option<String> {
    let text = |name: &str| {
        condition
            .elements
            .iter()
            .find(|(element, _)| element == name)
            .and_then(|(_, value)| match value {
                Value::Text(text) => Some(text.clone()),
                Value::Array(items) => match items.as_slice() {
                    [Value::Text(text)] => Some(text.clone()),
                    _ => None,
                },
                _ => None,
            })
    };
    let default_on = condition
        .elements
        .iter()
        .any(|(element, value)| element == "matchIfMissing" && *value == Value::Boolean(true));
    if default_on || text("havingValue")? != "true" {
        return None;
    }
    let name = text("name").or_else(|| text("value"))?;
    Some(match text("prefix") {
        Some(prefix) => format!("{}.{name}", prefix.trim_end_matches('.')),
        None => name,
    })
}

fn settings(dirs: &[&PathBuf]) -> Option<Vec<(String, String)>> {
    let mut lines = Vec::new();
    let mut read = false;
    for folder in dirs
        .iter()
        .flat_map(|dir| [dir.to_path_buf(), dir.join("config")])
    {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let file = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            if !file.starts_with("application") {
                continue;
            }
            match Path::new(file)
                .extension()
                .and_then(|extension| extension.to_str())
            {
                Some("yml" | "yaml") => return None,
                Some("properties") => {
                    read = true;
                    let text = std::fs::read_to_string(&path).ok()?;
                    lines.extend(
                        text.lines().filter_map(|line| line.split_once('=')).map(
                            |(name, value)| (name.trim().to_string(), value.trim().to_string()),
                        ),
                    );
                }
                _ => {}
            }
        }
    }
    read.then_some(lines)
}
