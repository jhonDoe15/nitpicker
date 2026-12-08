//! A panic on one file must not end the run: every subcommand hands that file back and keeps the other files'
//! results.
mod hostile;

use hostile::inputs::{self, Language};
use hostile::runs::{self, SUBCOMMANDS, Workspace};
use std::sync::Mutex;

/// Runs one test at a time: the engine uses every core.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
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
