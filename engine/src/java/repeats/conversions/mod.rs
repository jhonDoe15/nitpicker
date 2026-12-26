mod converter;
mod shape;

use super::{Run, Unit};
use crate::engine::finding::Finding;
use crate::engine::source::{ParentTable, walk};
use crate::java::types::index::simple_name;
use crate::java::types::scope::{FileScope, Resolver};
use converter::{Converter, Reach};
use rayon::prelude::*;
use shape::{Construction, Shapes};

const RULE: &str = "repeated-conversion";

struct Read {
    converters: Vec<Converter>,
    sites: Vec<Construction>,
}

fn read(run: &Run, unit: &Unit) -> Read {
    let _parents = ParentTable::of(unit.file.tree.root_node());
    let scope = FileScope::of(&unit.file);
    let resolver = Resolver::new(&run.project.index, &unit.file, &scope);
    let shapes = Shapes {
        run,
        unit,
        scope: &scope,
        resolver,
    };
    let mut found = Read {
        converters: Vec::new(),
        sites: Vec::new(),
    };
    walk(unit.file.tree.root_node(), |node| {
        found.converters.extend(shapes.converter(node));
        found.sites.extend(shapes.construction(node));
    });
    found
}

fn module(file: &str) -> &str {
    let Some(at) = file.find("src/") else { return "" };
    let set = file[at + 4..].find('/').map_or(file.len(), |end| at + 4 + end);
    &file[..set]
}

fn folder(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn visible(site: &Construction, converter: &Converter) -> bool {
    let held = converter.owner == converter.source || converter.owner == converter.target;
    site.file == converter.file
        || match converter.reach {
            Reach::File => false,
            Reach::Package => folder(&site.file) == folder(&converter.file),
            Reach::Everywhere => module(&site.file) == module(&converter.file) || held,
        }
}

fn advice(site: &Construction, converter: &Converter, second: Option<&Converter>, source: &str) -> String {
    let (name, at) = (
        format!("{}.{}", simple_name(&converter.owner), converter.method),
        &converter.file,
    );
    if second.is_some() {
        return format!("`{name}` in {at} is a second converter that does the same; keep one");
    }
    if converter.is_static && visible(site, converter) {
        format!("`{name}` in {at} already converts it this way; call it with `{source}`")
    } else {
        format!("`{name}` in {at} converts it this way but cannot be called as it is from here; make one both can call")
    }
}

fn related(site: &Construction, converter: &Converter) -> bool {
    let held = converter.reach == Reach::Everywhere
        && (converter.owner == converter.source || converter.owner == converter.target);
    let own = site.file == converter.file && site.start == converter.start;
    !own && site.target == converter.target && (module(&site.file) == module(&converter.file) || held)
}

fn finding(site: &Construction, converters: &[Converter]) -> Option<Finding> {
    let mut matches: Vec<(&Converter, String)> = converters
        .iter()
        .filter(|converter| related(site, converter))
        .filter_map(|converter| Some((converter, converter.source_in(site)?)))
        .collect();
    matches.sort_by_key(|(converter, _)| !(converter.is_static && visible(site, converter)));
    let (converter, source) = matches.first()?;
    let second = converters
        .iter()
        .find(|own| own.file == site.file && own.start == site.start);
    if second.is_some_and(|own| own.overrides || converter.overrides) {
        return None;
    }
    let (from, to) = (simple_name(&converter.source), simple_name(&converter.target));
    let message = format!(
        "`{to}` is built from `{from}` here as a converter already does it. {}, so a new field reaches every copy.",
        advice(site, converter, second, source)
    );
    Some(Finding {
        file: site.file.clone(),
        line: site.line,
        column: site.column,
        rule: RULE.to_string(),
        message,
        symbol: Some(format!("{} {}", converter.source, converter.target)),
        priority: None,
        arguments: None,
        end: None,
    })
}

pub fn run(run: &Run) -> Vec<Finding> {
    let all: Vec<Read> = run
        .checked()
        .map(|unit| {
            crate::engine::guard::file(super::COMMAND, &unit.relative, || read(run, unit)).unwrap_or_else(|_| Read {
                converters: Vec::new(),
                sites: Vec::new(),
            })
        })
        .collect();
    let (mut converters, mut sites) = (Vec::new(), Vec::new());
    for found in all {
        converters.extend(found.converters);
        sites.extend(found.sites);
    }
    converters.sort_by(|a, b| (&a.file, a.start).cmp(&(&b.file, b.start)));
    sites.iter().filter_map(|site| finding(site, &converters)).collect()
}
