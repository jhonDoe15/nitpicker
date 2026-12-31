use super::extends_in_a_circle;

#[test]
fn finds_a_circle_above_a_config_or_a_project_it_references() {
    let folder = std::env::temp_dir().join(format!("nitpicker-circles-{}", std::process::id()));
    for name in ["app", "node_modules/left", "node_modules/right"] {
        std::fs::create_dir_all(folder.join(name)).unwrap();
    }
    let cases = [
        ("alone.json", "{}", false),
        ("base.json", r#"{"extends":"./alone"}"#, false),
        ("twice.json", r#"{"extends":["./base.json","./alone.json"]}"#, false),
        ("missing.json", r#"{"extends":"./nowhere.json"}"#, false),
        ("self.json", r#"{"extends":"./self.json"}"#, true),
        ("one.json", r#"{"extends":"./two.json"}"#, true),
        ("two.json", r#"{"extends":"./one.json"}"#, true),
        (
            "app/tsconfig.json",
            r#"{"extends":["../alone.json","../one.json"]}"#,
            true,
        ),
        ("references.json", r#"{"references":[{"path":"./app"}]}"#, true),
        ("left.json", r#"{"extends":"left/config"}"#, true),
        (
            "node_modules/left/package.json",
            r#"{"exports":{"./config":{"require":"./a.json"}}}"#,
            false,
        ),
        ("node_modules/left/a.json", r#"{"extends":"right/config"}"#, true),
        (
            "node_modules/right/package.json",
            r#"{"exports":{"./config":{"types":"./b.json"}}}"#,
            false,
        ),
        ("node_modules/right/b.json", r#"{"extends":"left/config"}"#, true),
        ("each.json", r#"{"references":[{"path":"./other.json"}]}"#, false),
        ("other.json", r#"{"references":[{"path":"./each.json"}]}"#, false),
    ];
    for (name, text, _) in cases {
        std::fs::write(folder.join(name), text).unwrap();
    }
    for (name, _, is_circle) in cases {
        let config = folder.join(name).to_string_lossy().to_string();
        assert_eq!(extends_in_a_circle(&config), is_circle, "{name}");
    }
    let _ = std::fs::remove_dir_all(folder);
}
