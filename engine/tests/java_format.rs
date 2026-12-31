//! `java-format` against google-java-format 1.35.0 and palantir-java-format 2.90.0. The files of `expected/java-format`
//! are what the original's `--replace` writes for `fixtures/java-format/cases`: google-java-format in its own style,
//! with `--aosp`, and with `--skip-javadoc-formatting --skip-reflowing-long-strings` (`plain`), and
//! palantir-java-format with `--palantir`, and with `--skip-reflowing-long-strings` as well (`palantir-plain`). The
//! files of `fixtures/java-format/left` are for the original to judge, and so are those of `left-palantir` with
//! `--palantir`. `fixtures/java-format/releases` holds what palantir-java-format changed between releases, and
//! `expected/java-format/release-<version>` what each of them writes for it.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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

/// Runs the command on the list of a folder.
fn started(folder: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("java-format")
        .args([Path::new("--files"), &folder.join("files.txt")])
        .args([Path::new("--out"), &folder.join("out.txt")])
        .args([Path::new("--left"), &folder.join("left.txt")])
        .args(arguments)
        .output()
        .expect("engine runs")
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
    let output = started(&folder, arguments);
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
    assert_folder_written_like("cases", expected, arguments);
}

fn assert_folder_written_like(folder: &str, expected: &str, arguments: &[&str]) {
    let run = run(expected, folder, &[arguments, &["--replace"]].concat());
    let sources = files(&fixtures(folder));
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
fn writes_what_each_release_of_palantir_writes() {
    for version in ["2.89.0", "2.90.0", "2.91.0", "2.98.0", "2.99.0", "2.103.0"] {
        let arguments = ["--formatter-version", version, "--formatter-jdk", "21", "--palantir"];
        assert_folder_written_like("releases", &format!("release-{version}"), &arguments);
    }
}

#[test]
fn formats_like_every_version_it_is_asked_for_and_no_other() {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-java-format-versions-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    std::fs::write(folder.join("files.txt"), "").expect("list");
    let is_known = |style: &str, version: &str| {
        let flags = ["--formatter-version", version, "--palantir"];
        let count = if style == "palantir" { 3 } else { 2 };
        started(&folder, &flags[..count]).status.success()
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../languages/java/builds/format/engine-formatter.json");
    let ported: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("versions")).expect("JSON");
    for (style, versions) in ported["versions"].as_object().expect("styles") {
        for version in versions.as_array().expect("versions") {
            let version = version.as_str().expect("version");
            assert!(is_known(style, version), "{style} {version}");
        }
    }
    for version in ["2.88.0", "2.104.0", "2.103", "3.90.0", "1.35.0", "2.99.0-rc1", ""] {
        assert!(!is_known("palantir", version), "palantir {version}");
    }
    for version in ["1.27.0", "1.36.0", "2.90.0"] {
        assert!(!is_known("google", version), "google {version}");
    }
    std::fs::remove_dir_all(&folder).expect("removed");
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
