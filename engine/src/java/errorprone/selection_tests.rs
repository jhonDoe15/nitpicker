use super::{ErrorProne, HAND_BACK, JavaProject};
use crate::engine::finding::Finding;
use crate::engine::runner::{collect_files, parse, project_outline};
use crate::engine::source::SourceFile;
use crate::engine::{Language, Options};
use crate::java::Java;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

type Row<'a> = (&'a str, usize, usize);

fn by_check(findings: &[Finding]) -> BTreeMap<&str, Vec<Row<'_>>> {
    let handed: BTreeSet<_> = findings
        .iter()
        .filter(|row| row.rule == HAND_BACK)
        .flat_map(|row| row.message.split(',').map(|check| (row.file.as_str(), check)))
        .collect();
    let mut rows = BTreeMap::<&str, Vec<Row<'_>>>::new();
    for row in findings {
        if row.rule == HAND_BACK || handed.contains(&(row.file.as_str(), row.rule.as_str())) {
            continue;
        }
        let (line, column) = if row.rule.starts_with('!') {
            (0, 0)
        } else {
            (row.line, row.column)
        };
        rows.entry(&row.rule).or_default().push((&row.file, line, column));
    }
    for places in rows.values_mut() {
        places.sort_unstable();
    }
    rows
}

/// The checks each file is handed back to Error Prone for.
fn handed_files(findings: &[Finding]) -> BTreeMap<&str, BTreeSet<&str>> {
    let mut handed = BTreeMap::<&str, BTreeSet<&str>>::new();
    for row in findings.iter().filter(|row| row.rule == HAND_BACK) {
        handed
            .entry(row.file.as_str())
            .or_default()
            .extend(row.message.split(','));
    }
    handed
}

fn files_handed<'a>(handed: &BTreeMap<&'a str, BTreeSet<&'a str>>, check: &str) -> BTreeSet<&'a str> {
    handed
        .iter()
        .filter(|(_, checks)| checks.contains(check))
        .map(|(file, _)| *file)
        .collect()
}

fn findings(files: &[SourceFile], project: &JavaProject, only: Option<&[String]>) -> Vec<Finding> {
    files
        .par_iter()
        .flat_map_iter(|file| {
            let mut found = Vec::new();
            ErrorProne::check_selected(file, project, only, &mut found);
            found
        })
        .collect()
}

#[test]
fn each_error_prone_check_reports_the_same_alone() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let paths = collect_files(&[tests.join("fixtures/errorprone")], &Java);
    let outlines: Vec<_> = paths
        .par_iter()
        .filter_map(|path| project_outline(parse(path, &Java)?, &Java))
        .collect();
    let project = Java.project(&outlines, &Options::default(), true);
    let project = project.downcast_ref::<JavaProject>().expect("Java project");
    drop(outlines);
    let files: Vec<_> = paths.par_iter().filter_map(|path| parse(path, &Java)).collect();
    let raw = findings(&files, project, None);
    let all = by_check(&raw);
    let handed = handed_files(&raw);
    let expected = std::fs::read_to_string(tests.join("expected/errorprone.json")).expect("expected findings");
    let expected: Vec<(String, String, usize, usize)> = serde_json::from_str(&expected).expect("rows");
    let mut names: BTreeSet<String> = expected.into_iter().map(|(_, check, _, _)| check).collect();
    names.insert("NullAway".to_string());
    for name in names {
        let only = [name];
        let name = only[0].as_str();
        let selected = findings(&files, project, Some(&only));
        // A check the engine only hands back reports nothing, and hands back the same files alone.
        if !all.contains_key(name) && handed.values().any(|checks| checks.contains(name)) {
            assert_eq!(
                files_handed(&handed_files(&selected), name),
                files_handed(&handed, name),
                "{name}: files handed back"
            );
            continue;
        }
        let wanted = all.get(name).unwrap_or_else(|| panic!("{name}: nothing reported"));
        assert_eq!(by_check(&selected), BTreeMap::from([(name, wanted.clone())]), "{name}");
    }
}
