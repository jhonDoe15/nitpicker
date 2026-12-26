//! Inputs built to break the engine. Every subcommand must finish on each of them without crashing, write output of
//! its format, keep the results of the other files, and take at most about linear time as an input grows.
mod hostile;

use hostile::inputs::{self, FIXED, Language, SCALABLE, UNBALANCED};
use hostile::runs::{self, SUBCOMMANDS, Subcommand, Workspace};
use std::sync::Mutex;
use std::sync::PoisonError;
use std::time::Duration;

/// Runs one test at a time, so the timings are not disturbed by the other tests of this file.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// The size each scalable input starts at, for TypeScript and for Java; it is run at that size, twice and four times
/// it. The Java passes cost more per node, so their inputs start smaller.
const START: &[(&str, usize, usize)] = &[
    ("parentheses", 1_000, 250),
    ("brackets", 1_000, 250),
    ("braces", 1_000, 250),
    ("plus chain", 1_000, 250),
    ("number chain", 1_000, 250),
    ("read and number chain", 1_000, 250),
    ("boolean chain", 1_000, 250),
    ("mixed chain", 1_000, 250),
    ("nested plus", 1_000, 250),
    ("long line", 2_000, 250),
    ("methods", 500, 125),
    ("big file", 2_000, 250),
];

/// Growing faster than linear, with the issue that tracks each. These run at the start size only, checked for
/// crashes and output, until the issue is fixed.
const KNOWN_SLOW: &[(&str, &str, u32)] = &[("java", "mixed chain", 3408)];

/// Time at four times the size may be at most eight times the time at the start, plus this much for start-up noise.
const SLACK: Duration = Duration::from_millis(300);

fn of(language: Language) -> impl Iterator<Item = &'static Subcommand> {
    SUBCOMMANDS
        .iter()
        .filter(move |subcommand| subcommand.language == language)
}

fn lock() -> std::sync::MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner)
}

#[test]
fn every_subcommand_survives_every_fixed_input() {
    let _one = lock();
    let workspace = Workspace::new("fixed");
    let mut failures = Vec::new();
    for language in [Language::TypeScript, Language::Java] {
        for name in FIXED {
            let hostile = inputs::fixed(language, name);
            for subcommand in of(language) {
                let ran = workspace.run(subcommand, &hostile, &[]);
                if let Some(problem) = runs::problem(subcommand, &ran) {
                    failures.push(format!("{} on {name}: {problem}", subcommand.name));
                } else if !runs::kept_ordinary(subcommand, &ran) && ran.status == Some(0) {
                    failures.push(format!(
                        "{} on {name}: the ordinary file lost its results",
                        subcommand.name
                    ));
                } else if name.starts_with("over-deep") && !runs::handed_back(subcommand, &ran) {
                    failures.push(format!("{} on {name}: the file was not handed back", subcommand.name));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn unbalanced_brackets_in_regular_expressions_are_not_nesting() {
    let _one = lock();
    let workspace = Workspace::new("unbalanced");
    let subcommand = SUBCOMMANDS
        .iter()
        .find(|subcommand| subcommand.name == "typescript-structure")
        .expect("structure");
    for line in UNBALANCED {
        let ran = workspace.run(subcommand, line.repeat(25_000).as_bytes(), &[]);
        assert_eq!(runs::problem(subcommand, &ran), None, "{line}");
        assert!(!runs::handed_back(subcommand, &ran), "{line}: {}", ran.stderr);
    }
}

#[test]
fn time_grows_at_most_linearly() {
    let _one = lock();
    let workspace = Workspace::new("growth");
    let mut failures = Vec::new();
    for language in [Language::TypeScript, Language::Java] {
        for name in SCALABLE {
            let (_, typescript, java) = START.iter().find(|(input, _, _)| input == name).expect("start size");
            let start = if language == Language::TypeScript {
                *typescript
            } else {
                *java
            };
            for subcommand in of(language) {
                let known = KNOWN_SLOW
                    .iter()
                    .any(|(slow, input, _)| *slow == subcommand.name && input == name);
                let sizes = if known {
                    vec![start]
                } else {
                    vec![start, 2 * start, 4 * start]
                };
                let mut took = Vec::new();
                for size in sizes {
                    let ran = workspace.run(subcommand, &inputs::scalable(language, name, size), &[]);
                    if let Some(problem) = runs::problem(subcommand, &ran) {
                        failures.push(format!("{} on {name} of size {size}: {problem}", subcommand.name));
                    }
                    took.push(ran.took);
                }
                if !known && took[2] > took[0] * 8 + SLACK {
                    failures.push(format!(
                        "{} on {name}: {:?} at size {start}, {:?} at four times that",
                        subcommand.name, took[0], took[2]
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_panic_on_one_file_hands_back_only_that_file() {
    let _one = lock();
    let workspace = Workspace::new("panic");
    for subcommand in SUBCOMMANDS {
        let marker = if subcommand.language == Language::TypeScript {
            "d.ts"
        } else {
            "A.java"
        };
        let ordinary = inputs::scalable(subcommand.language, "methods", 3);
        let ran = workspace.run(subcommand, &ordinary, &["--debug", &format!("test-panic={marker}")]);
        assert_eq!(runs::problem(subcommand, &ran), None, "{}", subcommand.name);
        assert!(
            runs::kept_ordinary(subcommand, &ran),
            "{}: {}",
            subcommand.name,
            ran.output
        );
        assert!(
            runs::handed_back(subcommand, &ran),
            "{}: {}",
            subcommand.name,
            ran.output
        );
        let named = ran
            .stderr
            .lines()
            .any(|line| line.contains(" left ") && line.contains(marker) && line.contains(" to the caller: "));
        assert!(named, "{}: {}", subcommand.name, ran.stderr);
    }
}

#[test]
fn a_fifty_megabyte_file_is_read() {
    let _one = lock();
    let workspace = Workspace::new("big");
    for (language, names) in [
        (
            Language::TypeScript,
            &["typescript-structure", "typescript-import-extract"][..],
        ),
        (Language::Java, &["java-structure", "cpd"][..]),
    ] {
        let hostile = inputs::big_file(language, 50);
        for subcommand in of(language).filter(|subcommand| names.contains(&subcommand.name)) {
            let ran = workspace.run(subcommand, &hostile, &[]);
            assert_eq!(runs::problem(subcommand, &ran), None, "{}", subcommand.name);
        }
    }
}

#[test]
fn slow_files_are_named() {
    let _one = lock();
    let workspace = Workspace::new("slow");
    let subcommand = SUBCOMMANDS
        .iter()
        .find(|subcommand| subcommand.name == "typescript-structure")
        .expect("structure");
    let hostile = inputs::scalable(Language::TypeScript, "methods", 3);
    let quiet = workspace.run(subcommand, &hostile, &[]);
    assert!(!quiet.stderr.contains("slow file"), "{}", quiet.stderr);
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    let list = workspace.root.join("list.tsv");
    let named = command
        .args(["typescript-structure", "--slow-files", "0", "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let stderr = String::from_utf8_lossy(&named.stderr);
    assert!(named.status.success(), "{stderr}");
    assert!(
        stderr.contains("slow file:") && stderr.contains("typescript-structure d.ts") && stderr.contains("ok.ts"),
        "{stderr}"
    );
}

#[test]
fn the_release_profile_keeps_unwinding_so_a_panic_can_be_caught() {
    let manifest = include_str!("../Cargo.toml");
    let release = manifest.split("[profile.release]").nth(1).expect("release profile");
    let release = release.split("\n[").next().unwrap_or_default();
    assert!(!release.replace(' ', "").contains("panic=\"abort\""), "{release}");
}
