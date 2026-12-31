//! `java-format` against google-java-format 1.35.0 and palantir-java-format 2.90.0. The files of `expected/java-format`
//! are what the original's `--replace` writes for `fixtures/java-format/cases`: google-java-format in its own style,
//! with `--aosp`, and with `--skip-javadoc-formatting --skip-reflowing-long-strings` (`plain`), and
//! palantir-java-format with `--palantir`, and with `--skip-reflowing-long-strings` as well (`palantir-plain`). The
//! files of `fixtures/java-format/left` are for the original to judge, and so are those of `left-palantir` with
//! `--palantir`.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Run {
    written: BTreeMap<String, Vec<u8>>,
    unformatted: Vec<String>,
    left: Vec<String>,
}

fn fixtures(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/java-format")
        .join(name)
}

fn files(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let read = |path: PathBuf| {
        let name = path.file_name().expect("name").to_string_lossy().into_owned();
        (name, std::fs::read(path).expect("file"))
    };
    let entries = std::fs::read_dir(folder).expect("folder");
    entries.map(|entry| read(entry.expect("entry").path())).collect()
}

/// The names of the files that a list names.
fn listed(list: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(list).expect("list");
    let name = |line: &str| {
        let path = Path::new(line);
        path.file_name().expect("name").to_string_lossy().into_owned()
    };
    text.lines().map(name).collect()
}

/// Runs the command on a copy of a fixture folder.
fn run(test: &str, name: &str, arguments: &[&str]) -> Run {
    run_on(test, files(&fixtures(name)), arguments)
}

fn run_on(test: &str, given: BTreeMap<String, Vec<u8>>, arguments: &[&str]) -> Run {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-java-format-{test}-{}", std::process::id()));
    let sources = folder.join("sources");
    std::fs::create_dir_all(&sources).expect("sources");
    let mut list = String::new();
    for (name, content) in given {
        let file = sources.join(name);
        std::fs::write(&file, content).expect("copy");
        list += &format!("{}\n", file.display());
    }
    std::fs::write(folder.join("files.txt"), list).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("java-format")
        .args([Path::new("--files"), &folder.join("files.txt")])
        .args([Path::new("--out"), &folder.join("out.txt")])
        .args([Path::new("--left"), &folder.join("left.txt")])
        .args(arguments)
        .output()
        .expect("engine runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let run = Run {
        written: files(&sources),
        unformatted: listed(&folder.join("out.txt")),
        left: listed(&folder.join("left.txt")),
    };
    std::fs::remove_dir_all(&folder).expect("removed");
    run
}

fn assert_written_like(expected: &str, arguments: &[&str]) {
    let run = run(expected, "cases", &[arguments, &["--replace"]].concat());
    let sources = files(&fixtures("cases"));
    let expected = files(&fixtures("../../expected/java-format").join(expected));
    assert_eq!(run.left, Vec::<String>::new());
    assert!(expected.keys().eq(run.written.keys()));
    for (name, content) in &expected {
        let (wanted, found) = (
            String::from_utf8_lossy(content),
            String::from_utf8_lossy(&run.written[name]),
        );
        assert_eq!(found, wanted, "{name}");
    }
    let changed: Vec<&String> = expected
        .keys()
        .filter(|name| expected[*name] != sources[*name])
        .collect();
    assert_eq!(run.unformatted.iter().collect::<Vec<_>>(), changed);
}

#[test]
fn writes_what_the_original_writes() {
    assert_written_like("google", &[]);
}

#[test]
fn writes_the_style_of_android() {
    assert_written_like("aosp", &["--aosp"]);
}

#[test]
fn writes_the_style_of_palantir() {
    assert_written_like("palantir", &["--palantir"]);
}

#[test]
fn keeps_long_strings_in_the_style_of_palantir_when_told_to() {
    assert_written_like("palantir-plain", &["--palantir", "--skip-reflowing-long-strings"]);
}

#[test]
fn keeps_javadoc_and_long_strings_when_told_to() {
    assert_written_like("plain", &["--skip-javadoc-formatting", "--skip-reflowing-long-strings"]);
}

#[test]
fn writes_no_file_without_being_told_to() {
    let run = run("check", "cases", &[]);
    assert!(run.written == files(&fixtures("cases")));
    assert!(run.unformatted.contains(&"Statements.java".to_owned()));
    assert!(!run.unformatted.contains(&"Formatted.java".to_owned()));
}

fn assert_left(name: &str, arguments: &[&str]) {
    let run = run(name, name, &[arguments, &["--replace"]].concat());
    let sources = files(&fixtures(name));
    assert!(run.left.iter().eq(sources.keys()), "{:?}", run.left);
    assert_eq!(run.unformatted, Vec::<String>::new());
    assert!(run.written == sources);
}

#[test]
fn leaves_what_it_does_not_read_to_the_original() {
    assert_left("left", &[]);
}

#[test]
fn leaves_what_it_does_not_read_in_the_style_of_palantir() {
    assert_left("left-palantir", &["--palantir"]);
}

/// `refused.txt` has one file a line, each an error of the original.
#[test]
fn leaves_what_javac_does_not_parse_to_the_original() {
    let text = std::fs::read_to_string(fixtures("refused.txt")).expect("snippets");
    let snippets = text.lines().enumerate();
    let given: BTreeMap<String, Vec<u8>> = snippets
        .map(|(at, line)| (format!("{}.java", at + 1), format!("{line}\n").into_bytes()))
        .collect();
    for (test, arguments) in [("refused", &[][..]), ("refused-palantir", &["--palantir"])] {
        let run = run_on(test, given.clone(), arguments);
        let answered: Vec<&String> = given.keys().filter(|name| !run.left.contains(name)).collect();
        assert_eq!(answered, Vec::<&String>::new(), "{test}");
    }
}

#[test]
fn reads_markdown_comments_as_the_jdk_of_the_original_does() {
    let is_left = |test: &str, arguments: &[&str]| {
        let run = run(test, "left", arguments);
        run.left.contains(&"Markdown.java".to_owned())
    };
    assert!(!is_left("jdk-21", &["--formatter-jdk", "21"]));
    assert!(is_left("jdk-23", &["--formatter-jdk", "23"]));
    assert!(!is_left("palantir-21", &["--palantir", "--formatter-jdk", "21"]));
    assert!(is_left("palantir-23", &["--formatter-jdk", "23", "--palantir"]));
}
