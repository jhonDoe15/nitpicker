mod atoms;

use super::{Run, Unit};
use crate::engine::finding::Finding;
use crate::engine::source::{ParentTable, walk};
use crate::java::types::index::simple_name;
use crate::java::types::scope::{FileScope, Resolver};
use crate::repeated::{self, Key, Site};
use atoms::Reader;
use rayon::prelude::*;
use std::collections::BTreeMap;

fn conditions(run: &Run, unit: &Unit) -> Vec<(Key, Site)> {
    let _parents = ParentTable::of(unit.file.tree.root_node());
    let scope = FileScope::of(&unit.file);
    let resolver = Resolver::new(&run.project.index, &unit.file, &scope);
    let reader = Reader {
        project: &run.project,
        file: &unit.file,
        scope: &scope,
        resolver,
        constants: &run.constants,
    };
    let mut found = Vec::new();
    walk(unit.file.tree.root_node(), |node| {
        let Some(condition) = reader.condition(node) else {
            return;
        };
        let (line, column) = repeated::place(&unit.file.text, condition.node);
        let written = repeated::written(unit.file.text_of(condition.node));
        let (negated, home) = (condition.negated, condition.home);
        let area = unit
            .relative
            .rsplit_once('/')
            .map(|(folder, _)| folder.to_string())
            .unwrap_or_default();
        let site = Site {
            file: unit.relative.clone(),
            line,
            column,
            written,
            negated,
            home,
            area,
        };
        found.push(((condition.subject, condition.atoms), site));
    });
    found
}

pub fn run(run: &Run) -> Vec<Finding> {
    let walked: Vec<Vec<(Key, Site)>> = run
        .checked()
        .map(|unit| {
            crate::engine::guard::file(super::COMMAND, &unit.relative, || conditions(run, unit)).unwrap_or_default()
        })
        .collect();
    let mut sites: BTreeMap<Key, Vec<Site>> = BTreeMap::new();
    for (key, site) in walked.into_iter().flatten() {
        if run.usable(&key.0) {
            sites.entry(key).or_default().push(site);
        }
    }
    repeated::findings(sites, |id| simple_name(id).to_string())
}
