use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

const CONSTANTS: usize = if cfg!(debug_assertions) { 400 } else { 800 };
const LIMIT: Duration = Duration::from_secs(if cfg!(debug_assertions) { 60 } else { 30 });

fn run(command: &mut Command) {
    let done = command.output().unwrap_or_else(|error| panic!("{command:?}: {error}"));
    assert!(
        done.status.success(),
        "{command:?}\n{}",
        String::from_utf8_lossy(&done.stderr)
    );
}

#[test]
fn a_switch_over_a_large_enum_is_analysed_in_seconds() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-large-enum");
    let _ = std::fs::remove_dir_all(&root);
    let classes = root.join("classes");
    std::fs::create_dir_all(&classes).expect("work folder");
    let names: Vec<String> = (0..CONSTANTS).map(|at| format!("C{at}")).collect();
    let cases: String = names
        .iter()
        .enumerate()
        .map(|(at, name)| format!("case {name}: return {at};\n"))
        .collect();
    let constants = format!("public enum E {{ {} }}", names.join(", "));
    let switching = format!("class U {{ static int f(E e) {{ switch (e) {{\n{cases}default: return -1; }} }} }}");
    let sources = [("E.java", constants), ("U.java", switching)].map(|(name, text)| {
        std::fs::write(root.join(name), text).expect("source");
        root.join(name)
    });
    run(Command::new("javac").arg("-d").arg(&classes).args(sources));
    let [input, output] = ["input.txt", "effects.json"].map(|name| root.join(name));
    std::fs::write(&input, format!("main {}\n", classes.display())).expect("input");

    let started = Instant::now();
    let mut engine = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    run(engine
        .arg("effects")
        .arg("--input")
        .arg(&input)
        .arg("--output")
        .arg(&output));

    assert!(
        started.elapsed() < LIMIT,
        "{CONSTANTS} constants took {:?}",
        started.elapsed()
    );
    let report = std::fs::read_to_string(&output).expect("report");
    assert!(
        report.contains("\"classes\":3") && report.contains("\"oversizedMethods\":0"),
        "{report}"
    );
}
