//! `StaticIoAccess`: `fixtures/effects/classes/static_access` is `fixtures/effects/src/static_access` compiled with
//! `javac -g -proc:none --release 21` against `stubs`, and `static_access_app` is a second module compiled the same
//! way against both.
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

fn classes(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/effects/classes")
        .join(name)
}

fn rows(output: &Path) -> Vec<(String, String, String)> {
    let report: Value = serde_json::from_str(&std::fs::read_to_string(output).expect("report")).expect("json");
    let text = |row: &Value, key: &str| row[key].as_str().unwrap_or("").to_string();
    let rows = report["violations"].as_array().expect("rows").iter();
    let mut found: Vec<(String, String, String)> = rows
        .filter(|row| row["rule"] == "StaticIoAccess")
        .map(|row| (text(row, "method"), text(row, "holder"), text(row, "kind")))
        .collect();
    found.sort();
    found
}

fn named(expected: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
    expected
        .iter()
        .map(|(method, holder, kind)| (method.to_string(), holder.to_string(), kind.to_string()))
        .collect()
}

#[test]
fn only_io_through_statically_held_state_is_reported() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-static-access");
    std::fs::create_dir_all(&folder).expect("work folder");
    let (input, output) = (folder.join("input.txt"), folder.join("effects.json"));
    let text = format!(
        "main {}\nclasspath {}\n",
        classes("static_access").display(),
        classes("stubs").display()
    );
    std::fs::write(&input, text).expect("input");
    let _ = std::fs::remove_file(&output);
    let run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "effects",
            "--input",
            input.to_str().expect("path"),
            "--output",
            output.to_str().expect("path"),
        ])
        .output()
        .expect("engine runs");
    assert!(
        run.status.success(),
        "engine failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let found = rows(&output);
    let expected = [
        ("Composed.send", "Https", "remote"),
        ("Orders.cycleFirst", "Cycle", "remote"),
        ("Orders.cycleSecond", "Cycle", "remote"),
        ("Orders.inLambda", "Https", "remote"),
        ("Orders.setOnlyByItself", "Kept", "remote"),
        ("Orders.singleton", "Gateway", "remote"),
        ("Orders.staticClient", "Https", "remote"),
        ("Orders.staticConnection", "Rows", "database"),
        ("Orders.staticInterface", "Stores", "database"),
        ("Orders.throughAccessor", "Https", "remote"),
        ("Orders.throughHelper", "Https", "remote"),
    ];
    assert_eq!(found, named(&expected), "{found:?}");
}

fn app_beside(name: &str, dependency: bool) -> Vec<(String, String, String)> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("effects-static-access-{name}"));
    std::fs::create_dir_all(&folder).expect("work folder");
    let (library, app, stubs) = (classes("static_access"), classes("static_access_app"), classes("stubs"));
    let mut modules = vec![json!({ "id": "app", "main": [app], "classpath": [stubs, library],
        "dependency": if dependency { vec![&library] } else { Vec::new() }, "output": folder.join("app.json") })];
    if dependency {
        let output = folder.join("library.json");
        modules.insert(
            0,
            json!({ "id": "library", "main": [library], "classpath": [stubs], "output": output }),
        );
    }
    let request = folder.join("request.json");
    std::fs::write(&request, json!({ "modules": modules }).to_string()).expect("request");
    let engine = env!("CARGO_BIN_EXE_nitpicker-engine");
    let run = Command::new(engine)
        .arg("effects")
        .arg(&request)
        .output()
        .expect("engine runs");
    assert!(
        run.status.success(),
        "engine failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    rows(&folder.join("app.json"))
}

#[test]
fn a_static_holder_in_another_module_of_the_build_is_reported() {
    let expected = named(&[
        ("Checkout.singleton", "Gateway", "remote"),
        ("Checkout.staticClient", "Https", "remote"),
    ]);
    assert_eq!(app_beside("module", true), expected);
}

#[test]
fn a_static_holder_in_a_library_is_not_reported() {
    assert_eq!(app_beside("library", false), []);
}
