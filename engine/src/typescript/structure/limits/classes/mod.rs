//! The limits of the classes of a project, across its files: a class may extend one of another module.
pub mod links;
pub mod measures;

use super::parsed::{Facts, Read};
use crate::project::exceptions::Exceptions;
use crate::project::limits::classes::{Class, rows as judged};
use crate::project::rows::Row;
use crate::typescript::runner::Project;
use crate::typescript::structure::project::links::Links;
use links::Classes;

const ANONYMOUS: &str = "<anonymous>";

fn of_file<'f>(classes: &Classes<'f>, path: &'f str, facts: &'f Facts) -> Vec<Class<'f>> {
    let class = |(at, measure): (usize, &'f measures::Measure)| Class {
        path,
        name: measure.name.as_deref().unwrap_or(ANONYMOUS),
        line: measure.line,
        methods: measure.methods,
        fields: measure.fields,
        inheritance_depth: classes.depth((path, at)),
    };
    facts.classes.iter().enumerate().map(class).collect()
}

pub fn rows(project: &Project, (sources, read): (&[&str], &Read), links: &Links, exceptions: &Exceptions) -> Vec<Row> {
    let files = sources
        .iter()
        .filter_map(|file| Some((*file, read[file].as_ref().ok()?)));
    let classes = Classes {
        files: files.clone().collect(),
        links,
    };
    let measured: Vec<Class> = files.flat_map(|(path, facts)| of_file(&classes, path, facts)).collect();
    judged(&measured, project.policy.at(&["thresholds"]), exceptions)
}
