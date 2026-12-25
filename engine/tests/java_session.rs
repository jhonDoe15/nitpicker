//! A build session serves `java-module` requests from its inbox with the files a process of its own writes for each,
//! in any arrival order and with several in flight, stays inside its memory budget by running units one at a time when
//! two do not fit, and leaves callers to serve a request themselves when there is no session, it runs with other
//! settings or it dies. `fixtures/java-requests` compiles one class `shade.Api` twice, with and without
//! `@RestrictedApi` on its method, so two requests whose class paths name the copies in a different order differ.
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output};
use std::time::{Duration, Instant};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-session-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("scratch");
    folder
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

fn java_files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(folder).expect("folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "java") {
                found.push(path);
            }
        }
    }
    found
}

fn javac(out: &Path, sources: &[PathBuf]) {
    let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME"))
        .join("bin")
        .join("javac");
    let status = Command::new(javac)
        .arg("-d")
        .arg(out)
        .args(sources)
        .env_remove("JAVA_TOOL_OPTIONS")
        .status()
        .expect("javac runs");
    assert!(status.success());
}

/// Two class folders that hold `shade.Api`: `marked` with `@RestrictedApi` on `call`, `plain` without.
fn libraries(root: &Path) -> (PathBuf, PathBuf) {
    let base = fixtures().join("java-requests");
    let annotation = fixtures().join("errorprone-restricted").join("library").join("com");
    let (marked, plain) = (root.join("marked"), root.join("plain"));
    javac(
        &marked,
        &[java_files(&base.join("marked")), java_files(&annotation)].concat(),
    );
    javac(&plain, &java_files(&base.join("plain")));
    (marked, plain)
}

fn path_list(entries: &[&Path]) -> String {
    std::env::join_paths(entries)
        .expect("class path")
        .to_string_lossy()
        .into_owned()
}

fn engine() -> Command {
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
}

/// The module requests of the tests, writing into `out`: two that see `shade.Api` through class paths in a different
/// order, one with own rules, the structure and CPD over a source set, the first one again, and one
/// whose families read the platform of another Java version or other libraries.
fn requests(out: &Path, marked: &Path, plain: &Path) -> Vec<Value> {
    let uses = text(&fixtures().join("java-requests").join("sources"));
    let project = fixtures().join("java-structure");
    let main = text(&project.join("src/main/java/demo"));
    let restricted = |name: &str, entries: &[&Path]| {
        let report = text(&out.join(format!("{name}.json")));
        let arguments = [
            uses.as_str(),
            "--classpath",
            &path_list(entries),
            "--rules",
            "_ErrorProne",
            "--errorprone-only",
            "RestrictedApi",
            "--out",
            &report,
        ];
        json!({ "name": name, "command": "java", "arguments": arguments })
    };
    let compiled = |name: &str, flags: &[&str]| {
        let run = text(&fixtures().join("errorprone-engine-run"));
        let report = text(&out.join(format!("{name}.json")));
        let arguments = [&[run.as_str()], flags, &["--out", report.as_str()]].concat();
        json!({ "name": name, "command": "java", "arguments": arguments })
    };
    let module = |at: usize, families: Vec<Value>| json!({ "handBack": text(&out.join(format!("hand-back-{at}.json"))), "families": families });
    vec![
        module(0, vec![restricted("marked-first", &[marked, plain])]),
        module(1, vec![restricted("plain-first", &[plain, marked])]),
        module(
            2,
            vec![
                json!({ "name": "own", "command": "java", "arguments": [main, "--duplicates", "20", "--out", text(&out.join("own.json"))] }),
                json!({ "name": "structure", "command": "java-structure", "arguments": ["--structure", text(&out.join("structure.json")),
                "--classes", text(&out.join("classes.json")), "--project", text(&project), "src/main/java"] }),
                json!({ "name": "cpd", "command": "cpd", "arguments": ["--report", text(&out.join("cpd.xml")), "--tokens", "20", main] }),
            ],
        ),
        module(3, vec![restricted("again", &[marked, plain])]),
        module(
            4,
            vec![
                compiled("source", &["--source", "8"]),
                compiled(
                    "libraries",
                    &[
                        "--classpath",
                        &path_list(&[marked, plain]),
                        "--spotbugs-classpath",
                        &path_list(&[plain]),
                    ],
                ),
                compiled("release", &["--release", "17"]),
            ],
        ),
    ]
}

/// Every file in `out` but the request files, by name, with `out` itself written as `OUT`.
fn written(out: &Path) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = std::fs::read_dir(out)
        .expect("out")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with("request-"))
        .map(|name| {
            (
                name.clone(),
                std::fs::read_to_string(out.join(&name))
                    .expect("file")
                    .replace(&text(out), "OUT"),
            )
        })
        .collect();
    files.sort();
    files
}

fn write_requests(out: &Path, requests: &[Value]) -> Vec<PathBuf> {
    let paths = (0..requests.len())
        .map(|at| out.join(format!("request-{at}.json")))
        .collect::<Vec<_>>();
    for (path, request) in paths.iter().zip(requests) {
        std::fs::write(path, request.to_string()).expect("request");
    }
    paths
}

/// What each request writes in a `java-module` process of its own.
fn alone(root: &Path, marked: &Path, plain: &Path) -> Vec<(String, String)> {
    let out = root.join("alone");
    std::fs::create_dir_all(&out).expect("out");
    for path in write_requests(&out, &requests(&out, marked, plain)) {
        let ran = engine().arg("java-module").arg(&path).output().expect("engine runs");
        assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    }
    written(&out)
}

fn start(inbox: &Path, settings: &[&str], extra: &[&str]) -> Child {
    let mut session = engine();
    session
        .args(settings)
        .arg("session")
        .arg("--inbox")
        .arg(inbox)
        .args(extra)
        .stderr(std::process::Stdio::piped());
    let child = session.spawn().expect("session starts");
    let waited = Instant::now();
    while !inbox.join("session.json").exists() {
        assert!(
            waited.elapsed() < Duration::from_secs(30),
            "the session did not announce itself"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    child
}

/// Hands each request, in the order `order` gives, to the session at once from callers of their own.
fn submit(inbox: &Path, paths: &[PathBuf], order: &[usize], settings: &[&str]) -> Vec<Output> {
    let callers: Vec<Child> = order
        .iter()
        .map(|at| {
            let mut caller = engine();
            caller
                .args(settings)
                .arg("java-module")
                .arg("--session")
                .arg(inbox)
                .arg(&paths[*at]);
            caller
                .stderr(std::process::Stdio::piped())
                .spawn()
                .expect("caller runs")
        })
        .collect();
    callers
        .into_iter()
        .map(|caller| caller.wait_with_output().expect("caller ends"))
        .collect()
}

fn finish(inbox: &Path, session: Child) -> Output {
    std::fs::write(inbox.join("finish"), "").expect("finish");
    let output = session.wait_with_output().expect("session ends");
    assert!(output.status.success());
    output
}

fn stats(path: &Path) -> Vec<Value> {
    std::fs::read_to_string(path)
        .expect("stats")
        .lines()
        .map(|line| serde_json::from_str(line).expect("json"))
        .collect()
}

fn served(
    root: &Path,
    budget: Option<&str>,
    order: &[usize],
) -> (Vec<(String, String)>, Vec<Value>, (PathBuf, PathBuf)) {
    let (marked, plain) = libraries(root);
    let (out, inbox, counters) = (root.join("session"), root.join("inbox"), root.join("stats.jsonl"));
    std::fs::create_dir_all(&out).expect("out");
    let paths = write_requests(&out, &requests(&out, &marked, &plain));
    let switch = format!("build-stats={}", text(&counters));
    let budget = budget.map_or_else(Vec::new, |mb| vec!["--memory-budget-mb", mb]);
    let session = start(&inbox, &["--debug", &switch], &budget);
    for caller in submit(&inbox, &paths, order, &[]) {
        let stderr = String::from_utf8_lossy(&caller.stderr).into_owned();
        assert!(
            caller.status.success() && stderr.contains("served by the session"),
            "{stderr}"
        );
    }
    finish(&inbox, session);
    assert!(!inbox.join("session.json").exists());
    (written(&out), stats(&counters), (marked, plain))
}

#[test]
fn each_unit_writes_what_a_process_of_its_own_writes_in_any_order() {
    let root = scratch("same");
    let (session, counters, (marked, plain)) = served(&root, None, &[2, 1, 4, 3, 0]);
    let expected = alone(&root, &marked, &plain);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(session, expected);
    let by_name: std::collections::HashMap<&str, &str> = expected
        .iter()
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect();
    assert!(
        by_name["marked-first.json"].contains("RestrictedApi")
            && !by_name["plain-first.json"].contains("RestrictedApi")
    );
    let units: Vec<&Value> = counters.iter().filter(|line| line["unit"].is_string()).collect();
    assert_eq!(units.len(), 5, "{counters:?}");
    assert!(units.iter().all(|unit| unit["status"] == "done"
        && unit["inFlight"].as_u64() >= Some(1)
        && unit["store"]["hits"].is_u64()));
    let last = counters.last().expect("a session line");
    assert_eq!(last["session"], 5);
    assert!(last["store"]["hits"].as_u64() > Some(0), "{last}");
}

#[test]
fn a_budget_below_two_units_runs_them_one_at_a_time() {
    let root = scratch("budget");
    let (session, counters, (marked, plain)) = served(&root, Some("1"), &[0, 1, 2, 3, 4]);
    let expected = alone(&root, &marked, &plain);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(session, expected);
    let units: Vec<&Value> = counters.iter().filter(|line| line["unit"].is_string()).collect();
    assert_eq!(units.len(), 5, "{counters:?}");
    assert!(
        units.iter().all(|unit| unit["inFlight"] == 1 && unit["budgetMb"] == 1),
        "{counters:?}"
    );
}

#[test]
fn callers_serve_the_request_themselves_without_a_usable_session() {
    let root = scratch("fallback");
    let (marked, plain) = libraries(&root);
    let out = root.join("session");
    std::fs::create_dir_all(&out).expect("out");
    let paths = write_requests(&out, &requests(&out, &marked, &plain));
    let none = submit(&root.join("no-inbox"), &paths[..1], &[0], &[]);
    let other_inbox = root.join("other");
    let other = start(&other_inbox, &["--slow-files", "999999"], &[]);
    let differing = submit(&other_inbox, &paths[1..2], &[0], &[]);
    let quiet = String::from_utf8_lossy(&finish(&other_inbox, other).stderr).into_owned();
    let inbox = root.join("inbox");
    let mut dying = start(&inbox, &[], &[]);
    let pid = dying.id().to_string();
    assert!(
        Command::new("kill")
            .args(["-STOP", &pid])
            .status()
            .expect("kill")
            .success()
    );
    let caller = engine()
        .arg("java-module")
        .arg("--session")
        .arg(&inbox)
        .arg(&paths[2])
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("caller");
    let waited = Instant::now();
    while !std::fs::read_dir(&inbox)
        .expect("inbox")
        .flatten()
        .any(|entry| entry.file_name().to_string_lossy().ends_with(".java-module.json"))
    {
        assert!(
            waited.elapsed() < Duration::from_secs(30),
            "the request never reached the inbox"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    dying.kill().expect("kill");
    dying.wait().expect("reaped");
    let after = caller.wait_with_output().expect("caller ends");
    let expected = alone(&root, &marked, &plain);
    let found = written(&out);
    let _ = std::fs::remove_dir_all(&root);
    let reason = |output: &Output| String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(
        none[0].status.success() && reason(&none[0]).contains("no session; serving the request in this process"),
        "{}",
        reason(&none[0])
    );
    assert!(
        differing[0].status.success() && reason(&differing[0]).contains("other settings"),
        "{}",
        reason(&differing[0])
    );
    assert!(quiet.contains("session: 0 units"), "{quiet}");
    assert!(
        after.status.success() && reason(&after).contains("the session ended"),
        "{}",
        reason(&after)
    );
    let unserved =
        ["again", "hand-back-3", "source", "libraries", "release", "hand-back-4"].map(|name| format!("{name}.json"));
    let three: Vec<&(String, String)> = expected.iter().filter(|(name, _)| !unserved.contains(name)).collect();
    assert_eq!(found.iter().collect::<Vec<_>>(), three);
}

/// A class folder rebuilt in place between two units is read again: neither the folder's size nor its time changes.
#[test]
fn a_class_folder_rebuilt_between_units_is_read_again() {
    let root = scratch("rebuilt");
    let base = fixtures().join("java-requests");
    let annotation = fixtures().join("errorprone-restricted").join("library").join("com");
    let library = root.join("library");
    javac(
        &library,
        &[java_files(&base.join("marked")), java_files(&annotation)].concat(),
    );
    let (out, inbox) = (root.join("session"), root.join("inbox"));
    std::fs::create_dir_all(&out).expect("out");
    let all = requests(&out, &library, &library);
    let paths = write_requests(&out, &all[..1]);
    let session = start(&inbox, &[], &[]);
    let before = submit(&inbox, &paths, &[0], &[]);
    let marked = std::fs::read_to_string(out.join("marked-first.json")).expect("report");
    javac(&library, &java_files(&base.join("plain")));
    let after = submit(&inbox, &paths, &[0], &[]);
    let plain = std::fs::read_to_string(out.join("marked-first.json")).expect("report");
    finish(&inbox, session);
    let ran = engine()
        .arg("java-module")
        .arg(&paths[0])
        .output()
        .expect("engine runs");
    let alone = std::fs::read_to_string(out.join("marked-first.json")).expect("report");
    let _ = std::fs::remove_dir_all(&root);
    assert!(before[0].status.success() && after[0].status.success() && ran.status.success());
    assert!(marked.contains("RestrictedApi"), "{marked}");
    assert_eq!(plain, alone);
    assert!(!plain.contains("RestrictedApi"), "{plain}");
}

/// Under a budget no unit fits, the entries of the class path no waiting unit names are dropped between units, and a
/// later unit that names them again lists them again and writes what a process of its own writes.
#[test]
fn entries_dropped_under_pressure_are_listed_again() {
    let root = scratch("evicted");
    let (marked, plain) = libraries(&root);
    let (out, inbox, counters) = (root.join("session"), root.join("inbox"), root.join("stats.jsonl"));
    std::fs::create_dir_all(&out).expect("out");
    let paths = write_requests(&out, &requests(&out, &marked, &plain));
    let switch = format!("build-stats={}", text(&counters));
    let session = start(&inbox, &["--debug", &switch], &["--memory-budget-mb", "1"]);
    for at in [0, 2, 4, 3, 1] {
        let caller = submit(&inbox, &paths, &[at], &[]);
        assert!(
            caller[0].status.success(),
            "{}",
            String::from_utf8_lossy(&caller[0].stderr)
        );
    }
    finish(&inbox, session);
    let found = (written(&out), stats(&counters));
    let expected = alone(&root, &marked, &plain);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(found.0, expected);
    assert!(
        found.1.iter().any(|line| line["evicted"].as_u64() > Some(0)),
        "{:?}",
        found.1
    );
    let last = found.1.last().expect("a session line");
    assert!(last["store"]["evictions"].as_u64() > Some(0), "{last}");
}

/// A request the session cannot serve is answered as failed, and its caller serves it and stops as a process of its
/// own would.
#[test]
fn a_request_the_session_cannot_serve_is_served_by_its_caller() {
    let root = scratch("failed");
    let (inbox, request) = (root.join("inbox"), root.join("request-bad.json"));
    std::fs::write(&request, "{bad").expect("request");
    let session = start(&inbox, &[], &[]);
    let caller = submit(&inbox, std::slice::from_ref(&request), &[0], &[]);
    let quiet = String::from_utf8_lossy(&finish(&inbox, session).stderr).into_owned();
    let alone = engine().arg("java-module").arg(&request).output().expect("engine runs");
    let _ = std::fs::remove_dir_all(&root);
    let stderr = String::from_utf8_lossy(&caller[0].stderr).into_owned();
    assert_eq!(caller[0].status.code(), Some(2), "{stderr}");
    assert_eq!(alone.status.code(), Some(2));
    assert!(
        stderr.contains("could not serve it") && stderr.contains("not a module request"),
        "{stderr}"
    );
    assert!(quiet.contains("session: 1 units"), "{quiet}");
}

#[cfg(unix)]
fn stuck(root: &Path, inbox: &Path) -> Child {
    let (pipe, request) = (root.join("Stuck.java"), root.join("request-stuck.json"));
    assert!(Command::new("mkfifo").arg(&pipe).status().expect("mkfifo").success());
    let files = root.join("files.txt");
    std::fs::write(&files, text(&pipe)).expect("files");
    let arguments = json!([
        "--files",
        files,
        "--rules",
        "_ErrorProne",
        "--out",
        root.join("stuck.json")
    ]);
    let family = json!({ "name": "stuck", "command": "java", "arguments": arguments });
    std::fs::write(
        &request,
        json!({ "handBack": root.join("stuck-hand-back.json"), "families": [family] }).to_string(),
    )
    .expect("request");
    let caller = engine()
        .arg("java-module")
        .arg("--session")
        .arg(inbox)
        .arg(&request)
        .spawn()
        .expect("caller runs");
    let waited = Instant::now();
    while !std::fs::read_dir(inbox)
        .expect("inbox")
        .flatten()
        .any(|entry| entry.file_name().to_string_lossy().ends_with(".taken"))
    {
        assert!(
            waited.elapsed() < Duration::from_secs(30),
            "the session never took the request"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(300));
    caller
}

#[cfg(unix)]
fn ends(session: &mut Child) -> bool {
    let waited = Instant::now();
    while waited.elapsed() < Duration::from_secs(20) {
        if session.try_wait().expect("session").is_some() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    session.kill().expect("kill");
    session.wait().expect("reaped");
    false
}

#[cfg(unix)]
#[test]
fn a_stuck_unit_whose_caller_ended_holds_nothing_up() {
    let root = scratch("stuck");
    let (marked, plain) = libraries(&root);
    let (out, inbox) = (root.join("session"), root.join("inbox"));
    std::fs::create_dir_all(&out).expect("out");
    let paths = write_requests(&out, &requests(&out, &marked, &plain));
    let mut session = start(&inbox, &[], &["--memory-budget-mb", "1"]);
    let mut caller = stuck(&root, &inbox);
    caller.kill().expect("kill");
    caller.wait().expect("reaped");
    let next = submit(&inbox, &paths, &[0], &[]);
    std::fs::write(inbox.join("finish"), "").expect("finish");
    let ended = ends(&mut session);
    let report = out.join("marked-first.json").exists();
    let _ = std::fs::remove_dir_all(&root);
    let stderr = String::from_utf8_lossy(&next[0].stderr).into_owned();
    assert!(stderr.contains("served by the session") && report, "{stderr}");
    assert!(ended, "the session outlived its finish file");
}

#[cfg(unix)]
#[test]
fn a_session_with_a_stuck_unit_ends_when_its_folder_is_gone() {
    let root = scratch("removed");
    let inbox = root.join("inbox");
    let mut session = start(&inbox, &[], &[]);
    let mut caller = stuck(&root, &inbox);
    std::fs::remove_dir_all(&inbox).expect("inbox removed");
    let ended = ends(&mut session);
    let _ = caller.kill();
    let _ = caller.wait();
    let _ = std::fs::remove_dir_all(&root);
    assert!(ended, "the session outlived its folder");
}
