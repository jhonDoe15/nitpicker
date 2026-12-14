use super::early_exit::WorkBeforeEarlyExit;
use super::keyed_scan::RepeatedKeyedScan;
use super::pairing::FilteredPositionalPairing;
use crate::rust::rules::{lines, messages, places};

const EXITS: &str = r#"
fn sizes(paths: &[PathBuf]) -> Vec<usize> {
    let mut sizes = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        if !path.ends_with(".rs") {
            continue;
        }
        sizes.push(text.len());
    }
    paths.iter().filter_map(|path| {
        let parsed = parse_file(path)?;
        if path.starts_with("target") { return None; }
        Some(parsed)
    }).count();
    for path in paths {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        if text.is_empty() {
            continue;
        }
        let other = std::fs::read_to_string(path).unwrap_or_default();
        if queue.pop().is_some() {
            continue;
        }
        let names: Vec<_> = path.iter().collect();
        if path.is_dir() {
            log(path);
        }
    }
    sizes
}
"#;

#[test]
fn expensive_work_before_a_cheap_exit_is_reported() {
    assert_eq!(lines(&WorkBeforeEarlyExit, "src/a.rs", EXITS), [5, 12]);
    let found = messages(&WorkBeforeEarlyExit, EXITS);
    assert!(found[0].contains("`std::fs::read_to_string(path)` runs for every element"), "{}", found[0]);
}

const SCANS: &str = r#"
fn owners(files: &[File], people: &[Person]) -> Vec<String> {
    let mut found = Vec::new();
    for file in files {
        if let Some(owner) = people.iter().find(|person| person.id == file.owner) {
            found.push(owner.name.clone());
        }
        let count = people.iter().filter(|person| file.readers.contains(&person.id)).count();
        let same = files.iter().filter(|other| other.owner == file.owner).count();
    }
    files.iter().map(|file| people.iter().position(|person| file.owner == person.id)).count();
    for file in files {
        let local: Vec<Person> = load(file);
        let hit = local.iter().any(|person| person.id == file.owner);
        let fixed = people.iter().any(|person| person.id == 7);
    }
    found
}
"#;

#[test]
fn scans_by_a_key_of_the_element_are_reported() {
    assert_eq!(lines(&RepeatedKeyedScan, "src/a.rs", SCANS), [5, 11]);
    assert!(messages(&RepeatedKeyedScan, SCANS)[0].contains("`people` is scanned for every element of `files`"));
}

const PAIRS: &str = r#"
fn pairs(names: Vec<String>, sizes: Vec<u64>) -> Vec<(String, u64)> {
    let kept: Vec<&String> = names.iter().filter(|name| !name.is_empty()).collect();
    let wrong: Vec<_> = kept.iter().zip(sizes.iter()).collect();
    let lengths: Vec<usize> = kept.iter().map(|name| name.len()).collect();
    let right: Vec<_> = kept.iter().zip(lengths.iter()).collect();
    for i in 0..kept.len() {
        let pair = (kept[i], sizes[i]);
    }
    let at = kept.iter().position(|name| name.starts_with('a')).unwrap_or(0);
    let size = sizes[at];
    let mut rows = sizes.clone();
    rows.retain(|size| *size > 0);
    let zipped: Vec<_> = std::iter::zip(&names, &rows).collect();
    Vec::new()
}
"#;

#[test]
fn filtered_lists_paired_by_position_are_reported() {
    assert_eq!(lines(&FilteredPositionalPairing, "src/a.rs", PAIRS), [4, 8, 11, 14]);
    assert!(messages(&FilteredPositionalPairing, PAIRS)[1].contains("`sizes[i]` reads a position of `kept`"));
}

const MORE_PAIRS: &str = r#"
fn chained(a: &[Row], b: &[u32]) {
    let pairs: Vec<_> = a.iter().filter(|row| row.ok).zip(b.iter()).collect();
    let fine: Vec<_> = a.iter().zip(b.iter()).filter(|(row, _)| row.ok).collect();
    let kept: Vec<&Row> = a.iter().filter(|row| row.ok).collect();
    for (i, row) in kept.iter().enumerate() {
        let size = b[i];
    }
    let counts: Vec<_> = a.iter().map(|row| row.parts.iter().filter(|part| part.ok).count()).zip(b.iter()).collect();
}
"#;

#[test]
fn chained_filters_and_enumerated_positions_are_reported() {
    assert_eq!(lines(&FilteredPositionalPairing, "src/a.rs", MORE_PAIRS), [3, 7]);
}

const MORE_EXITS: &str = r#"
fn lines(reader: &mut Reader, rows: &[Row]) {
    loop {
        let line = reader.read_line(&mut buffer);
        if done { break; }
    }
    for row in rows {
        let all: Vec<_> = row.items.iter().collect();
        if row.skip { continue; }
    }
}
"#;

#[test]
fn reads_with_effects_and_plain_collects_are_left_alone() {
    assert!(lines(&WorkBeforeEarlyExit, "src/a.rs", MORE_EXITS).is_empty());
}

const BOUNDED: &str = r#"
fn bounded(files: &[File], people: &[Person]) {
    for file in files.iter().take(2) {
        let hit = people.iter().find(|person| person.id == file.owner);
    }
    for file in &files[..3] {
        let hit = people.iter().find(|person| person.id == file.owner);
    }
}
"#;

#[test]
fn scans_in_short_loops_are_left_alone() {
    assert!(lines(&RepeatedKeyedScan, "src/a.rs", BOUNDED).is_empty());
}

const IN_MACROS: &str = r#"
fn sizes(paths: &[PathBuf]) {
    println!("{}", paths.iter().filter_map(|path| {
        let parsed = parse_file(path)?;
        if path.starts_with("target") { return None; }
        Some(parsed)
    }).count());
}
fn owners(files: &[File], people: &[Person]) {
    for file in files {
        println!("{:?}", people.iter().find(|person| person.id == file.owner));
    }
}
fn pairs(names: Vec<String>, sizes: Vec<u64>) {
    let kept: Vec<&String> = names.iter().filter(|name| !name.is_empty()).collect();
    println!("{:?}", kept.iter().zip(sizes.iter()).collect::<Vec<_>>());
}
"#;

#[test]
fn findings_inside_macro_arguments_point_at_their_place_in_the_file() {
    assert_eq!(places(&WorkBeforeEarlyExit, IN_MACROS), [(4, 22)]);
    assert_eq!(places(&RepeatedKeyedScan, IN_MACROS), [(11, 26)]);
    assert_eq!(places(&FilteredPositionalPairing, IN_MACROS), [(16, 22)]);
}
