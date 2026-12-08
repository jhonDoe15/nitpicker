//! Inputs built to break the engine. Every subcommand must finish on each of them without crashing, write output of
//! its format and keep the results of the other files.
mod hostile;

use hostile::inputs::{self, FIXED, Language};
use hostile::runs::{self, SUBCOMMANDS, Subcommand, Workspace};
use std::sync::Mutex;

/// Runs one test at a time: the engine uses every core.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn of(language: Language) -> impl Iterator<Item = &'static Subcommand> {
    SUBCOMMANDS.iter().filter(move |subcommand| subcommand.language == language)
}

fn lock() -> std::sync::MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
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
                    failures.push(format!("{} on {name}: the ordinary file lost its results", subcommand.name));
                } else if name.starts_with("over-deep") && !runs::handed_back(subcommand, &ran) {
                    failures.push(format!("{} on {name}: the file was not handed back", subcommand.name));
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
        let marker = if subcommand.language == Language::TypeScript { "d.ts" } else { "A.java" };
        let ordinary = inputs::scalable(subcommand.language, "methods", 3);
        let ran = workspace.run(subcommand, &ordinary, &[("NITPICKER_ENGINE_TEST_PANIC", marker)]);
        assert_eq!(runs::problem(subcommand, &ran), None, "{}", subcommand.name);
        assert!(runs::kept_ordinary(subcommand, &ran), "{}: {}", subcommand.name, ran.output);
        assert!(runs::handed_back(subcommand, &ran), "{}: {}", subcommand.name, ran.output);
        assert!(ran.stderr.contains("left") && ran.stderr.contains("to the caller"), "{}: {}", subcommand.name, ran.stderr);
    }
}

#[test]
fn the_release_profile_keeps_unwinding_so_a_panic_can_be_caught() {
    let manifest = include_str!("../Cargo.toml");
    let release = manifest.split("[profile.release]").nth(1).expect("release profile");
    let release = release.split("\n[").next().unwrap_or_default();
    assert!(!release.replace(' ', "").contains("panic=\"abort\""), "{release}");
}
