//! `NullableReturnUse`: a caller that uses what a method returns without a null check, though the method can return
//! `null` or the other callers check it. It reads all Java files together.
mod calls;
mod classes;
mod uses;

use super::{Main, Row, row};
use calls::Target;
use classes::{Class, classes_of};
use rayon::prelude::*;
use regex::Regex;
use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::{Value, json};
use std::sync::OnceLock;
use uses::{Form, Outcome, SiteResult, Use};

/// A file with what its header imports.
pub struct Model<'a> {
    main: &'a Main<'a>,
    package: String,
    imports: Vec<String>,
    /// The type of each member imported by its name.
    statics: FxHashMap<String, String>,
    classes: Vec<Class<'a>>,
}

/// All classes by their simple name, as the place of their file and their place in it.
type Lookup<'a> = FxHashMap<&'a str, Vec<(usize, usize)>>;

pub struct Project<'a> {
    models: Vec<Model<'a>>,
    lookup: Lookup<'a>,
}

impl<'a> Project<'a> {
    fn class(&self, (file, class): (usize, usize)) -> &Class<'a> {
        &self.models[file].classes[class]
    }
}

fn patterns() -> &'static [Regex; 3] {
    static PATTERNS: OnceLock<[Regex; 3]> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        [
            r"(?m)^[\s\x{FEFF}]*package\s+([0-9A-Za-z_.]+)\s*(?:;|$)",
            r"(?m)^[\s\x{FEFF}]*import\s+([0-9A-Za-z_.]+(?:\.\*)?)\s*;",
            r"(?m)^[\s\x{FEFF}]*import\s+static\s+([0-9A-Za-z_.]+)\.([0-9A-Za-z_]+)\s*;",
        ]
        .map(|pattern| Regex::new(pattern).expect("pattern"))
    })
}

fn model<'a>(main: &'a Main<'a>) -> Model<'a> {
    let [package, import, imported_member] = patterns();
    let package = package
        .captures(main.text)
        .map_or_else(String::new, |found| found[1].to_string());
    Model {
        classes: classes_of(main, &package),
        imports: import
            .captures_iter(main.text)
            .map(|found| found[1].to_string())
            .collect(),
        statics: imported_member
            .captures_iter(main.text)
            .map(|found| (found[2].to_string(), found[1].to_string()))
            .collect(),
        package,
        main,
    }
}

#[derive(Clone, Copy, Default)]
struct Callers {
    total: usize,
    checked: usize,
}

/// Why a use is reported: what the message says of the method, or nothing when too little speaks for it.
fn origin(project: &Project, target: &Target, callers: Callers) -> Option<Value> {
    let Callers { total, checked } = callers;
    let class = project.class(target.class);
    let Some(nullable) = class.nullable[target.method] else {
        return (checked >= 3 && checked * 5 >= total * 4).then(|| json!({ "checked": checked, "callers": total }));
    };
    let peers = checked >= 1 && checked * 2 >= total;
    let alone = total <= 2 && nullable.why != "return";
    let file = project.models[target.class.0].main.display;
    (peers || alone).then(|| json!({ "why": nullable.why, "line": nullable.line, "file": file, "peers": peers }))
}

fn use_row(project: &Project, file: &str, target: &Target, used: &Use, callers: Callers) -> Option<Row> {
    let origin = origin(project, target, callers)?;
    let owner = project.class(target.class).name;
    let (form, passed_to) = match &used.form {
        Form::Plain(form) => (*form, ""),
        Form::PassedTo(called) => ("", called.as_str()),
    };
    let data = json!({
        "name": format!("{owner}.{}", target.name),
        "origin": origin,
        "form": form,
        "passedTo": passed_to,
        "variable": used.variable.unwrap_or_default(),
    });
    Some(row(file, used.line, data))
}

pub fn rows(files: &[Main]) -> Vec<Row> {
    let models: Vec<Model> = files.par_iter().filter(|main| !main.source.kotlin).map(model).collect();
    let mut lookup = Lookup::default();
    for (file, model) in models.iter().enumerate() {
        for (place, class) in model.classes.iter().enumerate() {
            lookup.entry(class.name).or_default().push((file, place));
        }
    }
    let project = Project { models, lookup };
    let sites: Vec<(usize, SiteResult)> = (0..project.models.len())
        .into_par_iter()
        .flat_map_iter(|file| {
            uses::sites_in(&project, file)
                .into_iter()
                .map(move |result| (file, result))
        })
        .collect();
    let mut callers: FxHashMap<(&str, &str, usize), Callers> = FxHashMap::default();
    for (_, result) in &sites {
        let count = callers.entry(result.target.key).or_default();
        count.total += 1;
        count.checked += usize::from(matches!(result.outcome, Outcome::Checked));
    }
    let mut reported = FxHashSet::default();
    let found = sites.iter().filter_map(|(file, SiteResult { target, outcome })| {
        let Outcome::Use(used) = outcome else { return None };
        let display = project.models[*file].main.display;
        let row = use_row(&project, display, target, used, callers[&target.key])?;
        let owner = project.class(target.class).name;
        reported.insert((*file, used.line, owner, target.name)).then_some(row)
    });
    found.collect()
}
