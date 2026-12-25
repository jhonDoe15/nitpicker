mod project_check;

use project_check::{assert_cases, reported};

const COMMAND: &str = "no-imported-state-change";

/// A module writes to an object, array or class that another module of the project exports: each way of writing, of
/// exporting and of importing. One finding for each object in a file, at the first write.
#[test]
fn a_module_that_changes_what_another_module_exports_is_reported() {
    assert_cases(
        COMMAND,
        "src/changes.tsx",
        "",
        include_str!("imported_state_change/reported.txt"),
    );
}

/// Silent: reads, own copies, libraries, stores, setters, other things of the same name, start-up files and
/// tests. A write while the module loads belongs to `report-module-load-effects`.
#[test]
fn code_that_leaves_the_state_of_other_modules_alone_is_silent() {
    assert_cases(
        COMMAND,
        "src/uses.tsx",
        "",
        include_str!("imported_state_change/silent.txt"),
    );
}

/// Both in one module of ordinary size.
#[test]
fn only_the_changes_are_reported_in_a_larger_module() {
    assert_cases(
        COMMAND,
        "src/auth/sign-in.ts",
        "",
        include_str!("imported_state_change/mixed.txt"),
    );
}

/// The message names the object and where it comes from.
#[test]
fn the_message_names_the_object_and_its_module() {
    let files = [
        ("src/settings.ts", "export const settings = { verbose: false };\n"),
        (
            "src/verbose.ts",
            "import { settings as shared } from './settings';\nexport const beVerbose = () => {\n  shared.verbose = true;\n};\n",
        ),
    ];
    assert_eq!(
        reported(COMMAND, "message", &files),
        ["src/verbose.ts:3 shared ./settings"]
    );
}

/// Cycles in what is followed end, and a part of a shared object is judged by what it was written as.
#[test]
fn chains_across_modules_and_classes_are_judged_by_what_they_end_in() {
    assert_cases(
        COMMAND,
        "src/edges.tsx",
        "",
        include_str!("imported_state_change/edges.txt"),
    );
}

/// Helpers that only tests use are test set-up.
#[test]
fn test_helpers_are_silent() {
    assert_cases(
        COMMAND,
        "src/helpers.ts",
        "",
        include_str!("imported_state_change/helpers.txt"),
    );
    let body =
        "import { settings } from './settings';\nexport const quiet = () => {\n  settings.verbose = false;\n};\n";
    let files = [
        ("src/latestUtils.ts", body),
        ("src/settings.ts", "export const settings = { verbose: false };\n"),
    ];
    assert_eq!(
        reported(COMMAND, "names", &files),
        ["src/latestUtils.ts:3 settings ./settings"]
    );
}
