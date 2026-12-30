//! The validation and logging libraries of the package a file is in, as the project's policy lists them.
use crate::typescript::lint_facts::{Asked, Fact};
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;

const ROOT_PACKAGE: &str = ".";
const EFFECT: &str = "effect";
const ERROR_FIELD: &str = "err-field";
const CAUGHT_VALUE: &str = "caught-value";

type Answered = Result<Vec<Fact>, String>;

/// The libraries nitpicker knows, as the caller hands them over, and those of the project.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Libraries {
    validation: Vec<Value>,
    logger: Vec<Value>,
    #[serde(skip)]
    project: Value,
}

impl Libraries {
    pub fn of_project(self, project: &Value) -> Libraries {
        Libraries {
            project: project.clone(),
            ..self
        }
    }
}

fn texts(value: &Value) -> impl Iterator<Item = String> + '_ {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|text| text.as_str().map(String::from))
}

/// The ids of one kind for the file: of its package and the packages around it, production before development, or of
/// the whole project outside them. `None` when the policy names no libraries.
fn ids(asked: &Asked, kind: &str) -> Option<Vec<String>> {
    let project = &asked.project.libraries.project;
    if !project.is_object() {
        return None;
    }
    let folder = Path::new(asked.file).parent().unwrap_or(Path::new("/"));
    let below = asked.project.below_root(&folder.to_string_lossy());
    let packages = &project["packages"];
    let around: Vec<&Value> = if below.starts_with("..") {
        Vec::new()
    } else {
        Path::new(&below)
            .ancestors()
            .map(|folder| folder.to_string_lossy())
            .filter_map(|folder| packages.get(if folder.is_empty() { ROOT_PACKAGE } else { &folder }))
            .collect()
    };
    if around.is_empty() {
        return Some(texts(&project[kind]).collect());
    }
    let mut found = Vec::new();
    for group in ["production", "development"] {
        for id in around.iter().flat_map(|package| texts(&package[group][kind])) {
            if !found.contains(&id) {
                found.push(id);
            }
        }
    }
    Some(found)
}

fn named<'l>(known: &'l [Value], ids: &[String]) -> Vec<&'l Value> {
    let known = |id: &String| known.iter().find(|library| library["id"] == **id);
    ids.iter().filter_map(known).collect()
}

/// The validation libraries of the file, or the one nitpicker suggests.
fn validation<'a>(asked: &'a Asked) -> Vec<&'a Value> {
    let known = &asked.project.libraries.validation;
    let found = named(known, &ids(asked, "validation").unwrap_or_default());
    if found.is_empty() {
        known.iter().take(1).collect()
    } else {
        found
    }
}

fn text(library: Option<&&Value>, key: &str) -> String {
    library
        .and_then(|library| library[key].as_str())
        .unwrap_or_default()
        .to_string()
}

pub fn effect(asked: &Asked) -> Answered {
    let found = ids(asked, "validation").unwrap_or_default();
    Ok(vec![("effect", found.iter().any(|id| id == EFFECT).to_string())])
}

pub fn phrase(asked: &Asked) -> Answered {
    Ok(vec![("phrase", text(validation(asked).first(), "phrase"))])
}

pub fn boundary_guard(asked: &Asked) -> Answered {
    let accepted = validation(asked);
    let primary = accepted.first();
    Ok(vec![
        ("phrase", text(primary, "phrase")),
        ("example", text(primary, "example")),
        ("call", text(primary, "call")),
        ("libraries", serde_json::to_string(&accepted).expect("json")),
    ])
}

pub fn loggers(asked: &Asked) -> Answered {
    let found = ids(asked, "logger").unwrap_or_default();
    Ok(vec![("loggers", serde_json::to_string(&found).expect("json"))])
}

pub fn logger_shapes(asked: &Asked) -> Answered {
    let ids = ids(asked, "logger");
    let known = &asked.project.libraries.logger;
    let mut shapes: Vec<&str> = Vec::new();
    for shape in named(known, ids.as_deref().unwrap_or_default())
        .into_iter()
        .filter_map(|library| library["shape"].as_str())
    {
        if !shapes.contains(&shape) {
            shapes.push(shape);
        }
    }
    if shapes.is_empty() {
        shapes = if ids.is_some() {
            vec![ERROR_FIELD, CAUGHT_VALUE]
        } else {
            vec![ERROR_FIELD]
        };
    }
    Ok(vec![("logger-shapes", shapes.join(","))])
}
