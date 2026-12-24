mod atoms;

use super::{Run, Unit};
use crate::engine::finding::Finding;
use crate::engine::source::{ParentTable, walk};
use crate::java::types::index::simple_name;
use crate::java::types::scope::{FileScope, Resolver};
use atoms::{Atom, Home, Reach, Reader};
use rayon::prelude::*;
use std::collections::BTreeMap;

const RULE: &str = "repeated-condition";

struct Site {
    file: String,
    line: usize,
    column: usize,
    written: String,
    negated: bool,
    home: Option<Home>,
}

fn advice(site: &Site, subject: &str, homes: &[(&Site, &Home)]) -> String {
    let package = |file: &str| file.rsplit_once('/').map(|(folder, _)| folder.to_string());
    let reached = homes.iter().find(|(held, home)| match home.reach {
        Reach::Everywhere => true,
        Reach::Package => package(&held.file) == package(&site.file),
        Reach::Nowhere => false,
    });
    let type_name = simple_name(subject);
    match reached {
        Some((held, home)) if home.negated == site.negated => {
            format!("`{type_name}.{}()` in {} already decides it; call that", home.method, held.file)
        }
        Some((held, home)) => {
            format!("`{type_name}.{}()` in {} decides the opposite; call it with `!`", home.method, held.file)
        }
        None => match homes.first() {
            Some((held, home)) => format!(
                "`{type_name}.{}()` in {} answers it but cannot be called from here; make it reachable and call it",
                home.method, held.file
            ),
            None => format!("Give `{type_name}` one method that answers it and call that"),
        },
    }
}

type Key = (String, Vec<Atom>);

fn conditions(run: &Run, unit: &Unit) -> Vec<(Key, Site)> {
    let _parents = ParentTable::of(unit.file.tree.root_node());
    let scope = FileScope::of(&unit.file);
    let resolver = Resolver::new(&run.project.index, &unit.file, &scope);
    let reader = Reader { project: &run.project, file: &unit.file, scope: &scope, resolver, constants: &run.constants };
    let mut found = Vec::new();
    walk(unit.file.tree.root_node(), |node| {
        let Some(condition) = reader.condition(node) else { return };
        let start = condition.node.start_position();
        let line_start = condition.node.start_byte() - start.column;
        let column = unit.file.text[line_start..condition.node.start_byte()].chars().count() + 1;
        let written = unit.file.text_of(condition.node).split_whitespace().collect::<Vec<_>>().join(" ");
        let (negated, home) = (condition.negated, condition.home);
        let site = Site { file: unit.relative.clone(), line: start.row + 1, column, written, negated, home };
        found.push(((condition.subject, condition.atoms), site));
    });
    found
}

fn findings(sites: BTreeMap<Key, Vec<Site>>) -> Vec<Finding> {
    let mut found = Vec::new();
    for ((subject, _), mut held) in sites {
        held.sort_by(|a, b| (&a.file, a.line, a.column).cmp(&(&b.file, b.line, b.column)));
        let first = held.first().map(|site| site.file.clone());
        if held.iter().all(|site| Some(&site.file) == first.as_ref()) {
            continue;
        }
        let homes: Vec<(&Site, &Home)> =
            held.iter().filter_map(|site| site.home.as_ref().map(|home| (site, home))).collect();
        for site in held.iter().filter(|site| site.home.is_none()) {
            let others: Vec<String> = held
                .iter()
                .filter(|other| other.file != site.file)
                .take(3)
                .map(|other| format!("{}:{}", other.file, other.line))
                .collect();
            let type_name = simple_name(&subject);
            let advice = advice(site, &subject, &homes);
            let message = format!(
                "`{}` decides the same thing about `{type_name}` as the condition at {}. {advice}, so a change \
                 reaches every copy.",
                site.written,
                others.join(", ")
            );
            found.push(Finding {
                file: site.file.clone(),
                line: site.line,
                column: site.column,
                rule: RULE.to_string(),
                message,
                symbol: Some(format!("{subject} {}", site.written)),
                priority: None,
                arguments: None,
                end: None,
            });
        }
    }
    found.sort();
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
    findings(sites)
}
