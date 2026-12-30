//! The limits of the functions under each source root, and the metrics of a project's functions and classes.
use super::parsed::Read;
use crate::project::by_code_units;
use crate::project::identity::Occurrences;
use crate::project::limits::functions::{Advice, Function, metrics, rows as of_file};
use crate::project::rows::Row;
use crate::typescript::runner::Project;
use crate::typescript::runner::layout::excluded::OUTPUT_FOLDERS;
use crate::typescript::runner::layout::roots::{PROJECT_ROOT, below_root, under_root};
use crate::typescript::structure::{ClassEntry, FunctionEntry};
use rayon::prelude::*;

const TEST_FOLDER: &str = "__tests__";
const DECLARATIONS: &str = ".d.ts";
const PERCENTILES: [(&str, f64); 3] = [("p50", 0.5), ("p90", 0.9), ("p95", 0.95)];
const NESTED: &str = "Nested functions count: move inner functions to module level, passing what they close over as \
                      one object.";
const DOMAIN: &str = "Code you move to domain/ must be pure: readonly parameters, properties and return types, no \
                      let, no loops, and no push, Map.set or other mutation.";

fn is_measured(project: &Project, root: &str, file: &str) -> bool {
    let below = below_root(file, root).unwrap_or(file);
    let mut folders = below.split('/').rev().skip(1);
    !OUTPUT_FOLDERS.iter().any(|folder| below_root(file, folder).is_some())
        && !folders.any(|folder| folder == TEST_FOLDER || folder.ends_with(DECLARATIONS))
        && project.layout.is_source_under_root(file, root)
}

/// The files whose functions are measured, by source root.
pub fn by_root(project: &Project) -> Vec<(&str, Vec<&str>)> {
    let files = |root| {
        let listed = project.listed_under(root).iter().map(String::as_str);
        let mut files: Vec<&str> = listed.filter(|file| is_measured(project, root, file)).collect();
        files.sort_by(|left, right| by_code_units(left, right));
        (root, files)
    };
    let roots = project.existing_roots(&project.layout.source_roots);
    roots.into_iter().map(files).collect()
}

/// Whether code of the file could move to the domain folder of its feature.
fn can_move_to_domain(file: &str, root: &str) -> bool {
    let feature = file.strip_prefix(&under_root(root, "main/features/"));
    let folder = feature.and_then(|rest| rest.split('/').nth(1));
    folder.is_some_and(|folder| !folder.is_empty() && folder != "domain")
}

fn measured(entry: &FunctionEntry) -> Function<'_> {
    Function {
        name: &entry.function,
        start: entry.start as usize,
        end: entry.end as usize,
        lines: entry.lines as usize,
        statements: entry.statements as usize,
        max_control_nesting: entry.max_control_nesting as usize,
        parameters: entry.parameters as usize,
        has_fixed_parameters: entry.fixed_by_type,
    }
}

fn unparsed(file: &str, reason: &str) -> Row {
    let message = format!("structure could not parse {file} ({reason}), so it measured the other files only.");
    Row::descriptive("unparsed-file", file, "unparsed-file", message)
}

/// A metric of all files under a root. With several roots its identity says which.
fn total(prefix: &str, [rule, identity, message, name]: [&str; 4], value: f64) -> Row {
    Row::descriptive(rule, PROJECT_ROOT, format!("{prefix}{identity}"), message).metric(name, value)
}

fn distribution(prefix: &str, kind: &str, values: impl Iterator<Item = u32>) -> Vec<Row> {
    let mut values: Vec<u32> = values.collect();
    values.sort_unstable();
    let at = |share: f64| values.get(((share * values.len() as f64).ceil() as usize).checked_sub(1)?);
    let ranked = PERCENTILES.map(|(name, share)| (name, at(share)));
    let ranked = ranked.into_iter().chain([("max", values.last())]);
    let row = |(name, value): (&str, Option<&u32>)| {
        let texts = [
            "distribution",
            &format!("{kind}:{name}"),
            &format!("{name} {kind}"),
            &format!("{kind}.{name}"),
        ];
        Some(total(prefix, texts, f64::from(*value?)))
    };
    ranked.filter_map(row).collect()
}

fn totals(prefix: &str, files: &[&str], read: &Read) -> Vec<Row> {
    let parsed: Vec<_> = files.iter().filter_map(|file| read[file].as_ref().ok()).collect();
    let functions = || parsed.iter().flat_map(|facts| &facts.analysis.functions);
    let classes = || parsed.iter().flat_map(|facts| &facts.analysis.classes);
    let lines: u64 = parsed.iter().map(|facts| u64::from(facts.analysis.lines)).sum();
    let summary = [
        ("files", files.len() as f64),
        ("lines", lines as f64),
        ("functions", functions().count() as f64),
        ("classes", classes().count() as f64),
    ];
    let summary = summary.map(|(name, value)| {
        let texts = [
            "structure",
            &format!("summary:{name}"),
            &format!("{name} summary"),
            name,
        ];
        total(prefix, texts, value)
    });
    let of_functions = |kind, value: fn(&FunctionEntry) -> u32| distribution(prefix, kind, functions().map(value));
    let of_classes = |kind, value: fn(&ClassEntry) -> u32| distribution(prefix, kind, classes().map(value));
    let mut found = summary.to_vec();
    found.extend(of_functions("functionLines", |entry| entry.lines));
    found.extend(of_functions("functionStatements", |entry| entry.statements));
    found.extend(of_functions("functionControlNesting", |entry| {
        entry.max_control_nesting
    }));
    found.extend(of_functions("functionParameters", |entry| entry.parameters));
    found.extend(of_classes("classLines", |entry| entry.lines));
    found.extend(of_classes("classMembers", |entry| entry.members));
    found
}

fn class_metrics(file: &str, classes: &[ClassEntry]) -> Vec<Row> {
    let mut named = Occurrences::default();
    let of_class = |class: &ClassEntry| -> Vec<Row> {
        let values = [
            ("lines", class.lines as usize),
            ("members", class.members as usize),
            ("methods", class.methods as usize),
        ];
        let place = (&*class.class, named.next(&class.class), class.start as usize);
        metrics(("class", file), place, &values).collect()
    };
    classes.iter().flat_map(of_class).collect()
}

fn of_root(project: &Project, prefix: &str, (root, files): (&str, &[&str]), read: &Read) -> Result<Vec<Row>, String> {
    let has_metrics = project.policy.records_metrics();
    let mut found = if has_metrics {
        totals(prefix, files, read)
    } else {
        Vec::new()
    };
    let functions = files.par_iter().map(|file| {
        let Ok(facts) = &read[file] else {
            return Ok(Vec::new());
        };
        let functions: Vec<Function> = facts.analysis.functions.iter().map(measured).collect();
        let advice = Advice {
            lines: Some(NESTED),
            split: can_move_to_domain(file, root).then_some(DOMAIN),
        };
        Ok(of_file(file, &project.text(file)?, &functions, (advice, has_metrics)))
    });
    found.extend(functions.collect::<Result<Vec<_>, String>>()?.into_iter().flatten());
    if has_metrics {
        let parsed = files.iter().filter_map(|file| Some((file, read[file].as_ref().ok()?)));
        found.extend(parsed.flat_map(|(file, facts)| class_metrics(file, &facts.analysis.classes)));
    }
    let reasons = files.iter().filter_map(|file| Some((file, read[file].as_ref().err()?)));
    found.extend(reasons.map(|(file, reason)| unparsed(file, reason)));
    Ok(found)
}

pub fn rows(project: &Project, measured: &[(&str, Vec<&str>)], read: &Read) -> Result<Vec<Row>, String> {
    let mut found = Vec::new();
    for (root, files) in measured {
        let prefix = if measured.len() == 1 {
            String::new()
        } else {
            format!("{root}|")
        };
        found.extend(of_root(project, &prefix, (root, files), read)?);
    }
    Ok(found)
}
