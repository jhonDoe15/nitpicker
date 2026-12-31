mod declared;
mod mentions;
pub use mentions::is_test_or_story;
mod objects;
pub mod repository;

use super::finding;
use crate::engine::finding::Finding;
use declared::Schema;
use mentions::Mentions;
use rayon::prelude::*;
use repository::Repository;
use std::collections::HashSet;
use std::path::Path;

pub const RULE: &str = "unread-setting";

type Candidate<'f> = (&'f String, String);

fn candidate<'f>(project: &Path, file: &'f String) -> Option<Candidate<'f>> {
    if !mentions::is_script(file) || mentions::is_test_or_story(file) {
        return None;
    }
    let text = crate::engine::source::read_text(&project.join(file))?;
    (declared::may_declare(&text) && !super::facts::is_generated(&text)).then_some((file, text))
}

fn schemas(repository: &Repository, project: &Path, candidates: &[Candidate]) -> Vec<Schema> {
    let read = |(file, text): &Candidate| {
        let place = repository.relative(&project.join(file));
        place.map_or_else(Vec::new, |place| declared::read(file, &place, text))
    };
    candidates.par_iter().flat_map_iter(read).collect()
}

pub fn findings(project: &Path, files: &[String]) -> Vec<Finding> {
    let candidates: Vec<Candidate> = files.par_iter().filter_map(|file| candidate(project, file)).collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    let repository = Repository::open(project);
    let schemas = schemas(&repository, project, &candidates);
    if schemas.is_empty() || !repository.is_whole() {
        return Vec::new();
    }
    let keys: HashSet<&str> = schemas
        .iter()
        .flat_map(|schema| schema.keys.iter().map(|key| key.name.as_str()))
        .collect();
    let mentions = Mentions::read(&repository, &keys);
    let mut found = Vec::new();
    for schema in &schemas {
        let is_unread = |key: &&declared::Key| !key.read && !mentions.reads(&schema.file, &key.name);
        let unread: Vec<_> = schema.keys.iter().filter(is_unread).collect();
        if unread.is_empty() || repository.is_library(&schema.file) || objects::handed_on(&repository, schema) {
            continue;
        }
        for key in unread {
            let message = format!(
                "This schema lists the environment variable `{}`, and nothing in the repository reads it, so setting \
                 it does nothing. Use it where it was meant to apply, or delete it.",
                key.name
            );
            found.push(finding(
                &schema.shown,
                (key.line, key.column),
                RULE,
                key.name.clone(),
                message,
            ));
        }
    }
    found
}
