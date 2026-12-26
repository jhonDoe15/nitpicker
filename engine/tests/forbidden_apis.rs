//! Runs `forbidden-apis` on the class files compiled from `tests/fixtures/forbidden-apis` and compares what it
//! writes with what forbiddenapis 3.10 reported on the same classes (`tests/expected/forbidden-apis-<case>.txt`;
//! `parity/forbidden-apis/refresh.sh` writes them with the tool and the fixture classes with javac 21). `shipped`
//! runs nitpicker's own signatures file, `nodebug` the same classes without line numbers and source files, `kinds` a
//! signatures file with every signature kind. The JDK is `NITPICKER_JDK_21`, `JAVA_HOME_21_X64` or `JAVA_HOME`.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const HANDED_BACK: i32 = 3;

fn major_of(home: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(home.join("release")).ok()?;
    let version = text
        .lines()
        .find_map(|line| line.strip_prefix("JAVA_VERSION="))?
        .trim_matches('"');
    version.split(['.', '-', '+']).next()?.parse().ok()
}

fn jdk() -> Option<PathBuf> {
    let named = ["NITPICKER_JDK_21", "JAVA_HOME_21_X64", "JAVA_HOME"];
    let found = named
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .map(PathBuf::from)
        .find(|home| major_of(home) == Some(21));
    if found.is_none() {
        assert!(std::env::var_os("CI").is_none(), "no JDK 21: set NITPICKER_JDK_21");
        eprintln!("forbidden-apis: no JDK 21 (NITPICKER_JDK_21), its rows are not compared");
    }
    found
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn fixtures() -> PathBuf {
    root().join("fixtures").join("forbidden-apis")
}

fn shipped_signatures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("languages/java/gradle/rules/forbidden-apis.txt")
}

fn run(jdk: &Path, signatures: &Path, library: &Path, folders: &[&Path], out: &Path) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command
        .arg("forbidden-apis")
        .arg("--signatures")
        .arg(signatures)
        .arg("--out")
        .arg(out);
    command
        .arg("--classpath")
        .arg(library)
        .arg("--jdk")
        .arg(jdk)
        .args(folders);
    command.output().expect("engine runs")
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("nitpicker-engine-forbidden-{name}-{}", std::process::id()))
}

fn compared(case: &str, classes: &str, signatures: &Path, expected: &str) {
    let Some(jdk) = jdk() else { return };
    let out = temp(case);
    let case_folder = fixtures().join(case);
    let library = fixtures().join("shipped/library");
    let output = run(&jdk, signatures, &library, &[&case_folder.join(classes)], &out);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let written = std::fs::read_to_string(&out).expect("report");
    let _ = std::fs::remove_file(&out);
    let (found, summary) = written.trim_end().rsplit_once('\n').expect("a summary line");
    let wanted = std::fs::read_to_string(root().join("expected").join(expected)).expect("expected");
    assert_eq!(
        found.lines().collect::<Vec<_>>(),
        wanted.trim_end().lines().collect::<Vec<_>>()
    );
    assert_eq!(
        summary,
        format!(
            "ERROR: Scanned {} class file(s) for forbidden API invocations, {} error(s).",
            count_classes(&case_folder.join(classes)),
            blocks(&wanted)
        )
    );
}

fn count_classes(folder: &Path) -> usize {
    let entries = std::fs::read_dir(folder)
        .expect("folder")
        .map(|entry| entry.expect("entry").path());
    entries
        .map(|path| {
            if path.is_dir() {
                count_classes(&path)
            } else {
                usize::from(path.extension().is_some_and(|kind| kind == "class"))
            }
        })
        .sum()
}

fn blocks(text: &str) -> usize {
    text.lines().filter(|line| line.starts_with("ERROR:   in ")).count()
}

#[test]
fn nitpickers_signatures_report_what_the_tool_reports() {
    compared(
        "shipped",
        "classes",
        &shipped_signatures(),
        "forbidden-apis-shipped.txt",
    );
}

#[test]
fn classes_without_line_numbers_are_placed_by_method() {
    compared(
        "shipped",
        "classes-nodebug",
        &shipped_signatures(),
        "forbidden-apis-nodebug.txt",
    );
}

#[test]
fn every_signature_kind_reports_what_the_tool_reports() {
    compared(
        "kinds",
        "classes",
        &fixtures().join("kinds/signatures.txt"),
        "forbidden-apis-kinds.txt",
    );
}

#[test]
fn every_folder_is_scanned_where_the_tool_reads_only_the_first() {
    let Some(jdk) = jdk() else { return };
    let (first, second, out) = (temp("first"), temp("second"), temp("two-folders"));
    let classes = fixtures().join("shipped/classes/fx");
    for (folder, class) in [(&first, "Clock.class"), (&second, "Pause.class")] {
        std::fs::create_dir_all(folder.join("fx")).expect("folder");
        std::fs::copy(classes.join(class), folder.join("fx").join(class)).expect("class file");
    }
    let output = run(
        &jdk,
        &shipped_signatures(),
        &fixtures().join("shipped/library"),
        &[&first, &second],
        &out,
    );
    assert!(output.status.success());
    let written = std::fs::read_to_string(&out).expect("report");
    for folder in [&first, &second, &out] {
        let _ = std::fs::remove_dir_all(folder);
        let _ = std::fs::remove_file(folder);
    }
    assert!(written.contains("ERROR:   in fx.Clock (Clock.java:4)"));
    assert!(written.contains("ERROR:   in fx.Pause (Pause.java:4)"));
    assert!(
        written.ends_with("2 class file(s) for forbidden API invocations, 26 error(s).\n"),
        "{written}"
    );
}

fn handed_back(name: &str, signatures: &str, folders: &[&str]) -> String {
    let Some(jdk) = jdk() else { return String::new() };
    let file = temp(&format!("{name}-signatures"));
    std::fs::write(&file, signatures).expect("signatures");
    let out = temp(&format!("{name}-report"));
    let folders: Vec<PathBuf> = folders
        .iter()
        .map(|folder| fixtures().join("shipped").join(folder))
        .collect();
    let folders: Vec<&Path> = folders.iter().map(PathBuf::as_path).collect();
    let output = run(&jdk, &file, &fixtures().join("shipped/library"), &folders, &out);
    let _ = std::fs::remove_file(&file);
    assert!(!out.exists(), "a handed-back run leaves no report");
    assert_eq!(output.status.code(), Some(HANDED_BACK));
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn a_class_pattern_is_left_to_the_tool() {
    assert!(handed_back("glob", "java.util.*\n", &["classes"]).contains("class patterns are not read"));
}

#[test]
fn a_signature_the_tool_rejects_is_left_to_the_tool() {
    let stderr = handed_back("missing", "does.not.Exist\n", &["classes"]);
    assert!(
        stderr.contains("Class 'does.not.Exist' not found on classpath"),
        "{stderr}"
    );
    assert!(handed_back("method", "java.lang.Thread#nope()\n", &["classes"]).contains("Method not found"));
    assert!(
        handed_back("bundled", "@includeBundled jdk-unsafe\n", &["classes"]).contains("Invalid line in signature file")
    );
}

#[test]
fn no_class_files_are_left_to_the_tool() {
    assert!(handed_back("none", "java.util.Date\n", &["library-src"]).contains("no class files"));
}

#[test]
fn a_signature_after_ignore_unresolvable_that_does_not_resolve_is_skipped() {
    let Some(jdk) = jdk() else { return };
    let file = temp("skipped-signatures");
    let out = temp("skipped-report");
    std::fs::write(
        &file,
        "java.util.Date\n@ignoreUnresolvable\ndoes.not.Exist\njava.lang.Thread#nope()\n",
    )
    .expect("signatures");
    let output = run(
        &jdk,
        &file,
        &fixtures().join("shipped/library"),
        &[&fixtures().join("shipped/classes")],
        &out,
    );
    let _ = std::fs::remove_file(&file);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let written = std::fs::read_to_string(&out).expect("report");
    let _ = std::fs::remove_file(&out);
    assert!(written.contains("Forbidden class/interface use: java.util.Date"));
    assert!(!written.contains("does.not.Exist"));
}

fn zipped(folder: &Path, target: &Path) {
    let mut writer = zip::ZipWriter::new(std::fs::File::create(target).expect("archive"));
    let options = zip::write::SimpleFileOptions::default();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in std::fs::read_dir(&next)
            .expect("folder")
            .map(|entry| entry.expect("entry").path())
        {
            if entry.is_dir() {
                pending.push(entry);
                continue;
            }
            let name = entry
                .strip_prefix(folder)
                .expect("inside")
                .to_string_lossy()
                .replace('\\', "/");
            writer.start_file(name, options).expect("entry");
            std::io::Write::write_all(&mut writer, &std::fs::read(&entry).expect("class")).expect("bytes");
        }
    }
    writer.finish().expect("archive");
}

#[test]
fn a_class_path_file_is_read_as_an_archive_whatever_its_name() {
    let Some(jdk) = jdk() else { return };
    let archive = temp("library.bak");
    zipped(&fixtures().join("shipped/library"), &archive);
    let out = temp("archived");
    let classes = fixtures().join("shipped/classes");
    let output = run(&jdk, &shipped_signatures(), &archive, &[&classes], &out);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let written = std::fs::read_to_string(&out).expect("report");
    let _ = std::fs::remove_file(&out);
    let _ = std::fs::remove_file(&archive);
    let wanted = std::fs::read_to_string(root().join("expected/forbidden-apis-shipped.txt")).expect("expected");
    let (found, _) = written.trim_end().rsplit_once('\n').expect("a summary line");
    assert_eq!(
        found.lines().collect::<Vec<_>>(),
        wanted.trim_end().lines().collect::<Vec<_>>()
    );
}
