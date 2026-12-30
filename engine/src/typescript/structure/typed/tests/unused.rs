//! What makes a declared prop or option a finding, given who names it.
use super::super::roles::Files;
use super::super::unused::{Registry, rows};
use super::{PRIVATE, case};
use crate::project::exceptions::Exceptions;
use serde_json::{Value, json};

const BUTTON: &str = "ui/Button.tsx";

fn call(names: &[&str]) -> Value {
    json!({ "kind": "call", "role": "production", "passes": { "all": false, "names": names } })
}

fn escape() -> Value {
    json!({ "kind": "escape", "role": "production" })
}

/// The identities found for one component with the prop `tone`, which it never reads when `unread`.
fn found(files: &[(&str, &str)], unread: bool, refs: &[Value]) -> Vec<String> {
    let all = [&[("package.json", PRIVATE)], files].concat();
    let case = case("", &all, &json!({}));
    let names: Vec<String> = files.iter().map(|(file, _)| case.path(file)).collect();
    let button = case.path(BUTTON);
    let member = json!({ "name": "tone", "fileName": button, "line": 1, "unread": unread });
    let target =
        json!({ "name": "Button", "fileName": button, "kind": "component", "members": [member], "refs": refs });
    let registry: Registry =
        serde_json::from_value(json!({ "targets": [target, target], "cloned": [] })).expect("a registry");
    let (places, workspace) = (case.places(), case.workspace());
    let files = Files::of(&names, &places, &workspace);
    let rows = rows(&registry, &files.files, &Exceptions::default()).expect("rows");
    rows.into_iter().map(|row| row.identity).collect()
}

#[test]
fn a_prop_no_caller_passes_is_found_each_time_it_is_declared() {
    let files = [(BUTTON, "")];
    assert_eq!(found(&files, false, &[call(&[])]), ["Button.tone", "Button.tone#2"]);
    assert_eq!(found(&files, false, &[call(&["tone"])]), [""; 0]);
    assert_eq!(found(&files, false, &[]), [""; 0]);
    assert_eq!(found(&files, false, &[call(&[]), escape()]), [""; 0]);
}

#[test]
fn a_prop_the_component_never_reads_is_found_when_a_caller_names_it() {
    let files = [(BUTTON, "")];
    assert_eq!(
        found(&files, true, &[call(&["tone"])]),
        ["Button.tone", "Button.tone#2"]
    );
    assert_eq!(found(&files, true, &[call(&["tone"]), escape()]), [""; 0]);
}

#[test]
fn a_prop_that_a_file_for_another_platform_may_read_is_left_alone() {
    let passed = [call(&["tone"])];
    let own = [(BUTTON, ""), ("ui/Button.ios.tsx", "export {};")];
    assert_eq!(found(&own, true, &passed), [""; 0]);
    let shown = [
        (BUTTON, ""),
        ("ui/Layout.tsx", "export { Button as Layout } from './Button';"),
        ("ui/Layout.web.tsx", "export function Layout() {}"),
    ];
    assert_eq!(found(&shown, true, &passed), [""; 0]);
    let one = [(BUTTON, ""), ("ui/Link.tsx", "export { Button };")];
    assert_eq!(found(&one, true, &passed), ["Button.tone", "Button.tone#2"]);
}
