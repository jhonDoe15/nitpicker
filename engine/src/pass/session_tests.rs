use super::served;

fn refusal(step: &[&str]) -> Option<String> {
    let steps = std::env::temp_dir().join(format!("nitpicker-session-steps-{}", std::process::id()));
    std::fs::write(&steps, format!("{}\n", serde_json::json!(step))).expect("written");
    let refused = served(&steps.display().to_string()).err();
    std::fs::remove_file(&steps).expect("removed");
    refused
}

#[test]
fn a_session_serves_listed_commands_with_absolute_paths_only() {
    let here = std::env::temp_dir().display().to_string();
    assert_eq!(refusal(&["helpers", "--ask", &here, "--project", &here, "--out", &here]), None);
    assert_eq!(
        refusal(&["helpers", "--project", &here]).as_deref(),
        Some("helpers would print its answer")
    );
    assert_eq!(
        refusal(&["token-copies", "--project", &here]).as_deref(),
        Some("token-copies runs in a process of its own")
    );
    for flag in ["--ask", "--excepted", "--files", "--project", "--request"] {
        assert_eq!(
            refusal(&["helpers", flag, "a/b"]).as_deref(),
            Some("a/b is not an absolute path"),
            "{flag}"
        );
    }
}
