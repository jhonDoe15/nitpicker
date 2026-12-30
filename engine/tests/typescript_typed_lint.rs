//! Runs the engine's typed lint rules on a fixture project against a real TypeScript 7 compiler when one is installed,
//! and compares with what the ESLint version of the rules reported for the same files with the JavaScript compiler. A
//! file outside the program gets a `!types` row.
mod lint_rows;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = Vec<serde_json::Value>;

fn compiler() -> Option<PathBuf> {
    if let Some(named) = std::env::var_os("NITPICKER_TYPESCRIPT_COMPILER") {
        return Some(PathBuf::from(named));
    }
    let platform = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "linux-x64",
        ("linux", "aarch64") => "linux-arm64",
        ("macos", "x86_64") => "darwin-x64",
        ("macos", "aarch64") => "darwin-arm64",
        ("windows", "x86_64") => "win32-x64",
        ("windows", "aarch64") => "win32-arm64",
        _ => return None,
    };
    let name = if cfg!(windows) { "tsc.exe" } else { "tsc" };
    let installed = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../node_modules/@typescript/typescript-{platform}/lib/{name}"));
    installed.is_file().then_some(installed)
}

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn lint(arguments: &[&std::ffi::OsStr], name: &str) -> Vec<Row> {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/typescript-typed-lint");
    let list = std::env::temp_dir().join(format!("nitpicker-engine-typed-lint-{name}-{}.tsv", std::process::id()));
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-typed-lint-{name}-{}.json",
        std::process::id()
    ));
    let lines: Vec<String> = [
        "src/domain/record.ts",
        "src/signatures/parameters.ts",
        "src/defaults/fallbacks.ts",
        "src/arguments/calls.ts",
        "src/delegation/methods.ts",
        "src/spreads/lists.ts",
        "src/spreads/keys.ts",
        "src/promises/detached.ts",
        "src/promises/optional.ts",
        "src/forwarding/aliases.ts",
        "src/forwarding/type_named.ts",
        "src/edges/globals.ts",
        "src/edges/underscores.ts",
        "src/presence/in_checks.ts",
        "src/presence/lookups.ts",
        "src/numbers/blank.ts",
        "src/lists/signals.ts",
        "src/patterns/strings.ts",
        "src/time/zones.ts",
        "src/chunks/streams.ts",
        "src/chunks/guarded.ts",
        "src/chunks/appended.ts",
        "src/collections/accumulators.ts",
        "src/collections/growing.ts",
        "src/unions/members.ts",
        "src/unions/predicates.ts",
        "src/versions/usage.ts",
        "src/unknown/domain.ts",
        "src/unknown/scopes.ts",
        "src/unknown/shapes.ts",
        "src/dropped_callbacks/dropped.test.ts",
        "src/handles/effects.ts",
        "src/memo/cache.ts",
        "src/memo/keyed.ts",
        "src/memo/owners.ts",
        "src/memo/made_elsewhere.ts",
        "src/memo/makers.ts",
        "src/subscriptions/handles.ts",
        "src/waterfalls/waits.ts",
        "src/json/stringify.ts",
        "outside.ts",
    ]
    .iter()
    .map(|file| format!("{}\t{file}", fixture.join(file).display()))
    .collect();
    std::fs::write(&list, lines.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", "exhaustive-union-predicate,no-accumulator-concat,no-array-spread-arguments,no-blank-number-coercion,no-chunkwise-stream-text,no-dropped-delegate-result,no-empty-every-signal,no-expanding-replacement-string,no-falsy-default,no-forwarding-method-alias,no-forwarding-wrapper,no-in-presence-check,no-local-time-zone,no-lookup-as-presence,no-mutating-method-in-domain,no-parameter-mutation,react-no-dropped-effect-handle,no-shadowed-spread-key,no-string-as-regex,no-swapped-arguments,no-unhandled-void-promise,no-union-order-dependence,no-unknown-in-domain,no-unversioned-orm-entity,no-dropped-test-callback,no-cached-rejection,no-dropped-subscription-handle,no-early-wait-on-started-work,no-lossy-json-stringify", "--files"])
        .arg(&list)
        .arg("--out")
        .arg(&out)
        .args(arguments)
        .arg("--project")
        .arg(fixture.join("tsconfig.json"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let rows = lint_rows::rows(std::fs::read_to_string(&out).expect("rows"));
    let _ = std::fs::remove_file(&list);
    let _ = std::fs::remove_file(&out);
    sorted(rows)
}

#[test]
fn typed_rules_match_the_plugin_on_the_fixture_project() {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; typed lint rules not compared");
        return;
    };
    let expected: Vec<Row> = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/expected/typescript-typed-lint.json"),
        )
        .expect("expected"),
    )
    .expect("json");
    assert_eq!(
        lint(&[std::ffi::OsStr::new("--compiler"), compiler.as_os_str()], "compiler"),
        sorted(expected)
    );
}

#[test]
fn every_file_says_that_it_has_no_types_without_the_compiler() {
    let missing = std::env::temp_dir().join("nitpicker-engine-no-such-compiler");
    let rows = lint(&[std::ffi::OsStr::new("--compiler"), missing.as_os_str()], "missing");
    let without_types: Vec<&Row> = rows.iter().filter(|row| row[1] == "!types").collect();
    assert_eq!(without_types.len(), 41);
    assert!(
        without_types
            .iter()
            .all(|row| row[4].as_str().is_some_and(|message| !message.is_empty())),
        "{rows:?}"
    );
}

/// Hands each connection's job line to the server and its answer line back, and tells `jobs` what it handed on.
#[cfg(unix)]
fn relay(
    listener: &std::os::unix::net::UnixListener,
    mut server: std::process::Child,
    jobs: &std::sync::mpsc::Sender<String>,
) {
    use std::io::{BufRead, BufReader, Write};
    let mut input = server.stdin.take().expect("stdin");
    let mut output = BufReader::new(server.stdout.take().expect("stdout"));
    for stream in listener.incoming() {
        let mut stream = stream.expect("connection");
        let mut job = String::new();
        BufReader::new(&stream).read_line(&mut job).expect("job");
        input.write_all(job.as_bytes()).expect("to server");
        input.flush().expect("flush");
        let mut answer = String::new();
        output.read_line(&mut answer).expect("answer");
        jobs.send(format!("{job}{answer}")).expect("jobs");
        stream.write_all(answer.as_bytes()).expect("to caller");
    }
}

#[cfg(unix)]
#[test]
fn the_shared_server_runs_the_typed_rules_as_the_call_itself_would() {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; the served typed lint rules are not compared");
        return;
    };
    let socket = std::env::temp_dir().join(format!("nitpicker-engine-typed-lint-{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&socket);
    let listener = std::os::unix::net::UnixListener::bind(&socket).expect("socket");
    let server = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("typescript-typed-serve")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("server");
    let pid = server.id();
    let (sender, jobs) = std::sync::mpsc::channel();
    std::thread::spawn(move || relay(&listener, server, &sender));

    let alone = lint(&[std::ffi::OsStr::new("--compiler"), compiler.as_os_str()], "alone");
    let served = [
        compiler.as_os_str(),
        std::ffi::OsStr::new("--server"),
        socket.as_os_str(),
    ];
    let served = |name| lint(&[&[std::ffi::OsStr::new("--compiler")][..], &served[..]].concat(), name);
    assert_eq!(served("served"), alone);
    assert_eq!(served("served-again"), alone);

    let handed: Vec<String> = jobs.try_iter().collect();
    assert_eq!(handed.len(), 2, "{handed:?}");
    assert!(
        handed.iter().all(|job| job.contains(r#""command":"typescript-lint""#)),
        "{handed:?}"
    );
    let answered = |exchange: &String| exchange.contains(r#"{"status":0,"#) && exchange.contains(r#""findings":[{"#);
    assert!(handed.iter().all(answered), "{handed:?}");
    let _ = Command::new("kill").arg(pid.to_string()).status();
    let _ = std::fs::remove_file(&socket);
}

fn with_sessions(compiler: &Path, sessions: &str, name: &str) -> Vec<Row> {
    let named = |text| std::ffi::OsStr::new(text);
    lint(
        &[
            named("--compiler"),
            compiler.as_os_str(),
            named("--typed-sessions"),
            named(sessions),
        ],
        name,
    )
}

fn without_types(row: &Row) -> bool {
    row[1] == "!types"
}

/// A compiler that runs `first` for its first session and is the real one for every other start.
/// The shell opens `started` exclusively; `mkdir` is no lock, as some versions of it succeed for two callers at once.
#[cfg(unix)]
fn failing_first(real: &Path, name: &str, first: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-typed-lint-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("folder");
    let script = folder.join("tsc");
    let (real, started) = (real.display(), folder.join("started").display().to_string());
    std::fs::write(&script, format!("#!/bin/sh\nif [ \"$1\" = --api ] && (set -C; : > '{started}') 2>/dev/null; then\n  real='{real}'\n  {first}\nfi\nexec '{real}' \"$@\"\n")).expect("script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("executable");
    script
}

#[test]
fn several_sessions_share_the_files_and_give_the_same_findings() {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; several sessions are not compared with one");
        return;
    };
    assert_eq!(
        with_sessions(&compiler, "4", "shared"),
        with_sessions(&compiler, "1", "single")
    );
}

#[cfg(unix)]
#[test]
fn a_session_that_does_not_open_leaves_its_files_to_the_others() {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; a session that does not open is not tested");
        return;
    };
    let failing = failing_first(&compiler, "unopened", "exit 1");
    assert_eq!(
        with_sessions(&failing, "2", "unopened"),
        with_sessions(&compiler, "1", "opened")
    );
    std::fs::remove_dir_all(failing.parent().expect("folder")).expect("removed");
}

#[cfg(unix)]
#[test]
fn a_compiler_that_stops_part_way_leaves_files_without_types_instead_of_without_findings() {
    let Some(compiler) = compiler() else {
        eprintln!("no TypeScript 7 compiler installed; a compiler that stops is not tested");
        return;
    };
    let whole = with_sessions(&compiler, "1", "whole");
    let stopping = failing_first(
        &compiler,
        "stopping",
        "dd bs=65536 count=300 2>/dev/null | \"$real\" \"$@\"; exit 1",
    );
    let stopped = with_sessions(&stopping, "1", "stopping");
    let unanswered: Vec<&serde_json::Value> = stopped
        .iter()
        .filter(|row| without_types(row))
        .map(|row| &row[0])
        .collect();
    let answered = |rows: &[Row]| {
        rows.iter()
            .filter(|row| !without_types(row) && !unanswered.contains(&&row[0]))
            .cloned()
            .collect::<Vec<Row>>()
    };
    let before = whole.iter().filter(|row| without_types(row)).count();
    assert!(
        unanswered.len() > before && unanswered.len() < 39,
        "{} files without types",
        unanswered.len()
    );
    assert_eq!(answered(&stopped), answered(&whole));
    assert!(
        stopped
            .iter()
            .filter(|row| without_types(row))
            .all(|row| !row[4].to_string().contains("did not open")),
        "{stopped:?}"
    );
    std::fs::remove_dir_all(stopping.parent().expect("folder")).expect("removed");
}

#[test]
fn refuses_a_session_count_that_is_no_number_above_zero() {
    for given in ["0", "many"] {
        let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
            .args(["typescript-lint", "--typed-sessions", given])
            .output()
            .expect("engine runs");
        assert!(!output.status.success());
        let told = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(told.contains("--typed-sessions needs a number above zero"), "{told}");
    }
}
