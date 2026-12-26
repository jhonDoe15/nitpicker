//! `SelfBuiltClient` (#5056) over `fixtures/owned`, with a stand-in for OkHttp.
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

fn findings(folders: &[&str]) -> Vec<(String, u64, String)> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/owned");
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let out = std::env::temp_dir().join(format!("nitpicker-engine-owned-{}-{run}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(folders.iter().map(|folder| fixtures.join(folder)))
        .args(["--rules", "SelfBuiltClient", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let mut found: Vec<(String, u64, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let file = finding["file"]
                .as_str()
                .expect("file")
                .rsplit(['/', '\\'])
                .next()
                .expect("name");
            (
                file.to_string(),
                finding["line"].as_u64().expect("line"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect();
    found.sort();
    found
}

fn lines(folders: &[&str]) -> Vec<(String, u64)> {
    findings(folders)
        .into_iter()
        .map(|(file, line, _)| (file, line))
        .collect()
}

#[test]
fn a_service_that_keeps_a_client_it_built_is_reported() {
    let expected: Vec<(String, u64)> = [11, 16, 21, 30]
        .iter()
        .map(|line| ("Reported.java".to_string(), *line))
        .collect();
    assert_eq!(lines(&["app", "lib"]), expected);
}

/// The project's own class around a client is a client to its users: a service that builds and keeps one is reported
/// as if it had built the client itself, also through a factory method, an interface or a second class around it.
#[test]
fn a_service_that_keeps_a_wrapper_it_built_around_a_client_is_reported() {
    let expected: Vec<(String, u64)> = [12, 20, 31, 39, 46, 53]
        .iter()
        .map(|line| ("Reported.java".to_string(), *line))
        .collect();
    let found: Vec<(String, u64)> = lines(&["wrapped", "lib"])
        .into_iter()
        .filter(|(file, _)| file == "Reported.java")
        .collect();
    assert_eq!(found, expected);
}

/// Silent: the wrapper or its client comes from outside or can be replaced, the class holds no client, the class is
/// wiring, a factory or a provider, or a client is made for one call, one tenant or one address.
#[test]
fn a_wrapper_that_can_be_replaced_or_holds_no_client_is_left_alone() {
    let found: Vec<(String, u64)> = lines(&["wrapped", "lib"])
        .into_iter()
        .filter(|(file, _)| file != "Reported.java")
        .collect();
    assert_eq!(found, []);
}

/// The message names the project's class, because that is what the constructor should take.
#[test]
fn the_message_names_the_wrapper_and_not_the_client_inside() {
    let told = findings(&["wrapped", "lib"])
        .into_iter()
        .find(|(file, line, _)| file == "Reported.java" && *line == 12);
    let expected = "This class builds its own `QueryClient`, so no test or configuration can give it another one. Take it \
                    as a constructor parameter.";
    assert_eq!(told.map(|(_, _, message)| message).as_deref(), Some(expected));
}

/// A subclass keeps what its superclass builds, and a default passed to `this(...)` is the wrapper's own. A wrapper that
/// builds its client only sometimes, or builds only itself, is not a client.
#[test]
fn a_wrapper_counts_when_it_always_builds_its_client() {
    let found = lines(&["chained", "lib"]);
    assert_eq!(
        found,
        [("Chains.java".to_string(), 41), ("Chains.java".to_string(), 46)]
    );
}

/// Silent: the factory or helper that is called is handed the client, the wrapper's own client is replaced from
/// outside, the client is passed in afterwards, the wrapper is accepted by a library type, or `HandBuiltBean` reports
/// the copy. Reported: a setter nobody calls, a client set in an initializer block and a wrapper built through its own
/// builder.
#[test]
fn a_wrapper_that_takes_its_client_from_outside_is_left_alone() {
    let own = [
        ("Tools.java", 93),
        ("Users.java", 60),
        ("Users.java", 65),
        ("Users.java", 70),
    ];
    let expected: Vec<(String, u64)> = own.iter().map(|(file, line)| (file.to_string(), *line)).collect();
    assert_eq!(lines(&["outside", "lib"]), expected);
}
