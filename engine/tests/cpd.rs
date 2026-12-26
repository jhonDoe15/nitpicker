//! Runs `cpd` on each fixture folder in `tests/fixtures/` and compares every token (image, start, end) and every
//! duplication with what PMD 7.16.0 gave through nitpicker's `CpdReport` (100 tokens, identifiers and literals
//! anonymized). `parity/cpd/` holds the scripts that wrote `tests/expected/<fixture>.txt` and `<fixture>-tokens.txt`.
use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

fn attribute<'a>(element: &'a str, name: &str) -> &'a str {
    let start = element.find(&format!(" {name}=\"")).expect("attribute") + name.len() + 3;
    &element[start..start + element[start..].find('"').expect("closing quote")]
}

fn unescaped(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn summary(xml: &str, prefix: &str) -> String {
    let mut out = String::new();
    let mut in_duplication = false;
    for line in xml.lines().map(str::trim) {
        if line.starts_with("<duplication ") {
            in_duplication = true;
            let _ = writeln!(
                out,
                "duplication lines={} tokens={}",
                attribute(line, "lines"),
                attribute(line, "tokens")
            );
        } else if line.starts_with("</duplication>") {
            in_duplication = false;
        } else if line.starts_with("<error ") {
            let text = |name: &str| unescaped(attribute(line, name)).replace(prefix, "");
            let _ = writeln!(out, "error {} {}", text("filename"), text("msg"));
        } else if line.starts_with("<file ") {
            let path = attribute(line, "path").replace(prefix, "");
            if in_duplication {
                let at = |name: &str| attribute(line, name).to_string();
                let _ = writeln!(
                    out,
                    "  {path} {}:{}-{}:{} tokens {}-{}",
                    at("line"),
                    at("column"),
                    at("endline"),
                    at("endcolumn"),
                    at("begintoken"),
                    at("endtoken")
                );
            } else {
                let _ = writeln!(out, "file {path} {}", attribute(line, "totalNumberOfTokens"));
            }
        }
    }
    out
}

fn compare(fixture: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixtures = root.join("fixtures").join(fixture);
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-{fixture}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("report folder");
    let report = folder.join("cpd.xml");
    let tokens = std::env::temp_dir().join(format!("nitpicker-engine-{fixture}-{}.txt", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("--debug")
        .arg(format!("cpd-tokens={}", tokens.display()))
        .args(["cpd", "--report"])
        .arg(&report)
        .arg(&fixtures)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let prefix = format!("{}/", fixtures.display());
    let mut found = summary(&std::fs::read_to_string(&report).expect("report"), &prefix);
    let skipped = report.with_file_name("cpd-skipped.txt");
    if let Ok(lines) = std::fs::read_to_string(&skipped) {
        found.extend(
            lines
                .lines()
                .map(|line| format!("skipped {}\n", line.replace(&prefix, ""))),
        );
        let _ = std::fs::remove_file(&skipped);
    }
    let found_tokens = std::fs::read_to_string(&tokens).expect("tokens").replace(&prefix, "");
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::fs::remove_file(&tokens);
    let expected_tokens =
        std::fs::read_to_string(root.join("expected").join(format!("{fixture}-tokens.txt"))).expect("expected");
    assert_eq!(found_tokens, expected_tokens);
    assert_eq!(
        found,
        std::fs::read_to_string(root.join("expected").join(format!("{fixture}.txt"))).expect("expected")
    );
}

#[test]
fn cpd_finds_what_pmd_cpd_finds() {
    compare("cpd");
}

/// PMD keeps one constructor detector for the whole run: `Open.java` leaves `class A {` open, so `A(` in
/// `Then.java` keeps its name as a constructor call and the two copies of the method differ.
#[test]
fn a_type_left_open_reaches_the_next_file() {
    compare("cpd-open");
}

/// Files PMD's lexer stops in become `<error>`s with PMD's message and leave no tokens, but the tokens before the
/// stop still move the constructor detector (`Open.java` leaves `class A {` open for `Then.java`); a malformed
/// Unicode escape is skipped with `CpdReport`'s line; bytes that are not UTF-8 are read as Java reads them.
#[test]
fn files_pmd_cannot_read_are_reported_as_pmd_reports_them() {
    compare("cpd-errors");
}

/// `CpdReport` follows links: a file reached twice is kept at the first path walked, a link that leads back to
/// a directory it is in is skipped with a `cpd-skipped.txt` line, and a broken link is ignored (PMD 7.16.0 gave
/// the same file list and line on this layout).
#[cfg(unix)]
#[test]
fn links_are_followed_as_cpd_report_follows_them() {
    use std::os::unix::fs::symlink;
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cpd-open");
    let root = std::env::temp_dir().join(format!("nitpicker-engine-cpd-links-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for folder in ["a", "b", "outside", "report"] {
        std::fs::create_dir_all(root.join(folder)).expect("folder");
    }
    std::fs::copy(fixtures.join("First.java"), root.join("a/First.java")).expect("copy");
    std::fs::copy(fixtures.join("Then.java"), root.join("b/Then.java")).expect("copy");
    std::fs::copy(fixtures.join("First.java"), root.join("outside/Out.java")).expect("copy");
    symlink("../a/First.java", root.join("b/Alias.java")).expect("link");
    symlink("../outside", root.join("b/out")).expect("link");
    symlink(".", root.join("a/self")).expect("link");
    symlink("missing.java", root.join("a/Dangling.java")).expect("link");
    let report = root.join("report/cpd.xml");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["cpd", "--report"])
        .arg(&report)
        .args([root.join("a"), root.join("b")])
        .status()
        .expect("engine runs");
    assert!(status.success());
    let prefix = format!("{}/", root.display());
    let files: Vec<String> = summary(&std::fs::read_to_string(&report).expect("report"), &prefix)
        .lines()
        .filter(|line| line.starts_with("file "))
        .map(str::to_string)
        .collect();
    let skipped = std::fs::read_to_string(root.join("report/cpd-skipped.txt"))
        .expect("skipped")
        .replace(&prefix, "");
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(
        files,
        [
            "file a/First.java 216",
            "file b/Then.java 216",
            "file b/out/Out.java 216"
        ]
    );
    assert_eq!(skipped, "a/self: symbolic link loop\n");
}
