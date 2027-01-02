//! Runs `_JavacLint` on the folders of `tests/fixtures/javac-lint` and compares what it reports with the
//! warnings `javac` gives for the same sources (`-Xlint:rawtypes,unchecked,deprecation,removal,cast` and the categories
//! on by default, `--release` the javac's major, or N for a folder whose name starts with `release<N>`).
//! It runs once per javac major the engine matches (`MAJORS`), with that JDK as `--jdk`, against the rows
//! `parity/javac/lint.sh` wrote with the same JDK. Rows are compared as a multiset of file, line, rule and text, except
//! the categories a file is handed back for, which must be the ones `HANDED_BACK` lists.
//! `NEEDED_CASTS` lists the casts javac calls redundant although the code does not compile without them.
//! The `lombok` folder has a test of its own, against the lint compile with Lombok, which keeps the list of what is
//! different (`LOMBOK_DIFFERENCES`).
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = (String, u64, String, String);

/// The files whose answers depend on what the engine does not work out, and the categories they leave to javac.
const HANDED_BACK: &[(&str, &str)] = &[
    ("calls/c/KeptAround.java", "rawtypes"),
    ("calls/c/KeptAround.java", "unchecked"),
    ("calls/c/KeptRaw.java", "rawtypes"),
    ("calls/c/KeptRaw.java", "unchecked"),
    ("calls/c/Open.java", "cast"),
    ("calls/c/Open.java", "unchecked"),
    ("cast/p/Anon.java", "unchecked"),
    ("cast/p/Outer.java", "cast"),
    ("cast/p/Outer.java", "unchecked"),
    ("cast/p/Unsure.java", "cast"),
    ("deprecation/q/Elements.java", "deprecation"),
    ("deprecation/q/Elements.java", "removal"),
    ("deprecation/use/TagUse.java", "deprecation"),
    ("deprecation/use/TagUse.java", "removal"),
    ("deprecation/use/Uses.java", "unchecked"),
    ("imports/b/User.java", "deprecation"),
    ("imports/b/User.java", "removal"),
    ("imports/b/User2.java", "deprecation"),
    ("imports/b/User2.java", "removal"),
    ("inferred/v/AnnotatedRaw.java", "unchecked"),
    ("inferred/v/BoundedLoops.java", "unchecked"),
    ("inferred/v/Chains.java", "unchecked"),
    ("inferred/v/Choices.java", "unchecked"),
    ("inferred/v/Inside.java", "unchecked"),
    ("inferred/v/Linked.java", "cast"),
    ("inferred/v/Linked.java", "unchecked"),
    ("inferred/v/Made.java", "unchecked"),
    ("inferred/v/Printed.java", "deprecation"),
    ("inferred/v/Printed.java", "removal"),
    ("inferred/v/PrintedInside.java", "deprecation"),
    ("inferred/v/PrintedInside.java", "removal"),
    ("inferred/v/PrintedOverride.java", "deprecation"),
    ("inferred/v/PrintedOverride.java", "removal"),
    ("inferred/v/PrintedRaw.java", "unchecked"),
    ("inferred/v/RawBounds.java", "cast"),
    ("inferred/v/RawBounds.java", "unchecked"),
    ("inferred/v/RawResult.java", "unchecked"),
    ("inferred/v/RawSpread.java", "unchecked"),
    ("inferred/v/RawSupertype.java", "unchecked"),
    ("inferred/v/Redeclared.java", "unchecked"),
    ("inferred/v/Shadowed.java", "unchecked"),
    ("members/m/Patterns.java", "deprecation"),
    ("members/m/Patterns.java", "removal"),
    ("members/m/Patterns.java", "unchecked"),
    ("names/n/Branches.java", "cast"),
    ("names/n/Branches.java", "unchecked"),
    ("names/n/InferredCasts.java", "cast"),
    ("names/n/InferredCasts.java", "unchecked"),
    ("names/n/InferredLoops.java", "unchecked"),
    ("names/n/KeptBranches.java", "cast"),
    ("names/n/KeptBranches.java", "unchecked"),
    ("names/n/KeptCasts.java", "unchecked"),
    ("names/n/LoopVars.java", "unchecked"),
    ("names/n/NeededCasts.java", "cast"),
    ("names/n/NeededCasts.java", "unchecked"),
    ("names/n/Permits.java", "unchecked"),
    ("names/n/SilentCasts.java", "cast"),
    ("names/n/WildVars.java", "unchecked"),
    ("names/n/WrittenCasts.java", "unchecked"),
    ("packages/a/package-info.java", "deprecation"),
    ("packages/a/package-info.java", "removal"),
    ("packages/b/package-info.java", "deprecation"),
    ("packages/b/package-info.java", "removal"),
    ("packages/c/package-info.java", "deprecation"),
    ("packages/c/package-info.java", "removal"),
    ("packages/d/package-info.java", "deprecation"),
    ("packages/d/package-info.java", "removal"),
    ("packages/e/package-info.java", "deprecation"),
    ("packages/e/package-info.java", "removal"),
    ("packages/h/package-info.java", "deprecation"),
    ("packages/h/package-info.java", "removal"),
    ("raw/p/Basics.java", "unchecked"),
    ("raw/p/ClassArguments.java", "unchecked"),
    ("raw/p/Inner.java", "unchecked"),
    ("raw/p/Supers.java", "unchecked"),
    ("raw/q/References.java", "rawtypes"),
    ("raw/q/References.java", "unchecked"),
    ("release8/b/User.java", "deprecation"),
    ("release8/b/User.java", "removal"),
    ("release8/b/User2.java", "deprecation"),
    ("release8/b/User2.java", "removal"),
    ("unchecked/p/Kept.java", "unchecked"),
    ("unchecked/p/Raw.java", "unchecked"),
    ("unchecked/r/Handed.java", "unchecked"),
    ("unchecked/u/Handed.java", "unchecked"),
];

/// The rows of the casts the engine names as needed, which it does not report, so that nitpicker can drop the ones
/// javac gives for a file handed back to it.
const NEEDED_CASTS: &[(&str, u64, &str)] = &[
    ("names/n/NeededCasts.java", 23, "redundant cast to List"),
    ("names/n/NeededCasts.java", 24, "redundant cast to List"),
    ("names/n/NeededCasts.java", 25, "redundant cast to Class"),
    ("names/n/NeededCasts.java", 26, "redundant cast to Class"),
    ("names/n/NeededCasts.java", 27, "redundant cast to List"),
];

/// What a javac before 21 adds to `HANDED_BACK`: casts to arrays of `? extends Object` types, whose verdict depends on
/// the operand's array type.
const HANDED_BACK_BEFORE_21: &[(&str, &str)] = &[("unchecked/r/ObjectBoundArrays.java", "unchecked")];

/// What a javac from 25 adds to `HANDED_BACK`: it checks the type of the `var` of a `for` over elements for raw types,
/// which the engine cannot answer where javac infers what the loop goes over, and the types it infers for lambda
/// parameters and such a `var` for deprecated classes.
const HANDED_BACK_FROM_25: &[(&str, &str)] = &[
    ("inferred/v/BoundedLoops.java", "deprecation"),
    ("inferred/v/BoundedLoops.java", "removal"),
    ("inferred/v/Bounds.java", "deprecation"),
    ("inferred/v/Bounds.java", "removal"),
    ("inferred/v/Captured.java", "deprecation"),
    ("inferred/v/Captured.java", "removal"),
    ("inferred/v/CapturedLists.java", "deprecation"),
    ("inferred/v/CapturedLists.java", "removal"),
    ("inferred/v/Chains.java", "deprecation"),
    ("inferred/v/Chains.java", "removal"),
    ("inferred/v/Choices.java", "deprecation"),
    ("inferred/v/Choices.java", "rawtypes"),
    ("inferred/v/Choices.java", "removal"),
    ("inferred/v/Inside.java", "deprecation"),
    ("inferred/v/Inside.java", "removal"),
    ("inferred/v/Lines.java", "deprecation"),
    ("inferred/v/Lines.java", "removal"),
    ("inferred/v/Lower.java", "deprecation"),
    ("inferred/v/Lower.java", "removal"),
    ("inferred/v/Made.java", "deprecation"),
    ("inferred/v/Made.java", "removal"),
    ("inferred/v/Streams.java", "deprecation"),
    ("inferred/v/Streams.java", "removal"),
    ("inferred/v/Variables.java", "deprecation"),
    ("inferred/v/Variables.java", "rawtypes"),
    ("inferred/v/Variables.java", "removal"),
    ("inferred/v/Wild.java", "deprecation"),
    ("inferred/v/Wild.java", "removal"),
    ("names/n/InferredLoops.java", "deprecation"),
    ("names/n/InferredLoops.java", "rawtypes"),
    ("names/n/InferredLoops.java", "removal"),
    ("names/n/LoopVars.java", "deprecation"),
    ("names/n/LoopVars.java", "removal"),
    ("names/n/Vars.java", "deprecation"),
    ("names/n/Vars.java", "removal"),
];

/// The javac majors the engine matches, with the file of the rows that javac gives.
const MAJORS: &[(u32, &str)] = &[
    (17, "javac-lint-17.json"),
    (21, "javac-lint.json"),
    (25, "javac-lint-25.json"),
];

/// Folders whose sources need release 21, left out for an older javac (as `lint.sh` does).
const NEEDS_21: &[&str] = &["members"];

fn major_of(home: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(home.join("release")).ok()?;
    let version = text
        .lines()
        .find_map(|line| line.strip_prefix("JAVA_VERSION="))?
        .trim_matches('"');
    let first = version.split(['.', '-', '+']).next()?;
    let major = if first == "1" {
        version.split('.').nth(1)?
    } else {
        first
    };
    major.parse().ok()
}

/// The JDK of a major: `NITPICKER_JDK_<major>`, then `JAVA_HOME_<major>_X64` (as `actions/setup-java` sets it), then
/// `JAVA_HOME` when it is that major.
fn jdk_of(major: u32) -> Option<PathBuf> {
    let named = [
        format!("NITPICKER_JDK_{major}"),
        format!("JAVA_HOME_{major}_X64"),
        "JAVA_HOME".to_string(),
    ];
    named
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .map(PathBuf::from)
        .find(|home| major_of(home) == Some(major))
}

const LOMBOK: &str = "lombok";

/// What the engine answers otherwise than the lint compile with Lombok (`lint.sh --lombok`): a file and category it
/// hands back, and in the files it answers, a row it does not have and a row only it has. javac names a raw type with
/// the type annotations on it. Rows are compared as a set: javac gives the row of a raw field once more for the members
/// Lombok wrote from it.
const LOMBOK_DIFFERENCES: &[&str] = &[
    "handed back: lombok/f/Lazy.java cast",
    "handed back: lombok/f/Lazy.java dep-ann",
    "handed back: lombok/f/Lazy.java deprecation",
    "handed back: lombok/f/Lazy.java rawtypes",
    "handed back: lombok/f/Lazy.java removal",
    "handed back: lombok/f/Lazy.java strictfp",
    "handed back: lombok/f/Lazy.java synchronization",
    "handed back: lombok/f/Lazy.java unchecked",
    "handed back: lombok/f/More.java unchecked",
    "handed back: lombok/f/Uses.java unchecked",
    "handed back: lombok/l/Service.java cast",
    "handed back: lombok/l/Service.java dep-ann",
    "handed back: lombok/l/Service.java deprecation",
    "handed back: lombok/l/Service.java rawtypes",
    "handed back: lombok/l/Service.java removal",
    "handed back: lombok/l/Service.java strictfp",
    "handed back: lombok/l/Service.java synchronization",
    "handed back: lombok/l/Service.java unchecked",
    "missed: lombok/f/Uses.java:44 rawtypes found raw type: @lombok.NonNull List",
    "extra: lombok/f/Uses.java:44 rawtypes found raw type: List",
];

fn found_in(
    case: &Path,
    name: &str,
    (jdk, major): (&Path, u32),
    more: &[&str],
) -> (Vec<Row>, BTreeSet<(String, String)>) {
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-javac-lint-{major}-{name}-{}.json",
        std::process::id()
    ));
    let digits: String = name
        .strip_prefix("release")
        .unwrap_or_default()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let release = digits.parse::<u32>().unwrap_or(major).to_string();
    let engine = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(case)
        .args(["--rules", "_JavacLint", "--release", &release, "--jdk"])
        .arg(jdk)
        .arg("--out")
        .arg(&out)
        .args(more)
        .status();
    let status = engine.expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", case.display());
    let text = |finding: &serde_json::Value, key: &str| finding[key].as_str().expect("text").to_string();
    let relative = |file: String| format!("{name}/{}", file.strip_prefix(&prefix).unwrap_or(&file));
    let rows = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            (
                relative(text(finding, "file")),
                finding["line"].as_u64().expect("line"),
                text(finding, "rule"),
                text(finding, "message"),
            )
        })
        .collect();
    let mut handed = BTreeSet::new();
    for hand_back in report["handBacks"].as_array().map_or_default(Vec::as_slice) {
        for rule in hand_back["rules"].as_array().expect("rules") {
            handed.insert((
                relative(text(hand_back, "file")),
                rule.as_str().expect("rule").to_string(),
            ));
        }
    }
    (rows, handed)
}

fn counted(rows: impl IntoIterator<Item = Row>) -> BTreeMap<Row, i64> {
    let mut counts = BTreeMap::new();
    for row in rows {
        *counts.entry(row).or_insert(0) += 1;
    }
    counts
}

#[test]
fn lint_warnings_are_the_ones_javac_gives() {
    let mut ran = Vec::new();
    for &(major, expected) in MAJORS {
        match jdk_of(major) {
            Some(jdk) => {
                compared(&jdk, major, expected);
                ran.push(major);
            }
            None if std::env::var_os("CI").is_some() => panic!("no JDK {major}: set NITPICKER_JDK_{major}"),
            None => eprintln!("javac-lint: no JDK {major} (NITPICKER_JDK_{major}), its rows are not compared"),
        }
    }
    assert!(!ran.is_empty(), "no JDK of {MAJORS:?}");
}

fn compared(jdk: &Path, major: u32, expected: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let expected: Vec<Row> =
        serde_json::from_str(&std::fs::read_to_string(root.join("expected").join(expected)).expect("expected"))
            .expect("rows");
    let (mut found, mut handed, mut names) = (Vec::new(), BTreeSet::new(), BTreeSet::new());
    for case in std::fs::read_dir(root.join("fixtures").join("javac-lint")).expect("fixtures") {
        let case = case.expect("entry").path();
        let name = case
            .file_name()
            .and_then(|name| name.to_str())
            .expect("name")
            .to_string();
        if name == LOMBOK || (major < 21 && NEEDS_21.contains(&name.as_str())) {
            continue;
        }
        let (rows, files) = found_in(&case, &name, (jdk, major), &[]);
        found.extend(rows);
        handed.extend(files);
        names.insert(name);
    }
    let folder = |file: &str| file.split('/').next().unwrap_or_default().to_string();
    let of_major = match major {
        ..21 => HANDED_BACK_BEFORE_21,
        25.. => HANDED_BACK_FROM_25,
        _ => &[],
    };
    let listed: BTreeSet<(String, String)> = HANDED_BACK
        .iter()
        .chain(of_major)
        .filter(|(file, _)| names.contains(&folder(file)))
        .map(|(file, rule)| (file.to_string(), rule.to_string()))
        .collect();
    assert_eq!(handed, listed, "hand-backs with javac {major}");
    let (needed, found): (Vec<Row>, Vec<Row>) = found.into_iter().partition(|row| row.2 == "needed-cast");
    let named: BTreeSet<(&str, u64, &str)> = needed
        .iter()
        .map(|(file, line, _, text)| (file.as_str(), *line, text.as_str()))
        .collect();
    assert_eq!(
        named,
        NEEDED_CASTS.iter().copied().collect(),
        "needed casts with javac {major}"
    );
    for (file, line, text) in NEEDED_CASTS {
        assert!(
            expected.contains(&(file.to_string(), *line, "cast".to_string(), text.to_string())),
            "javac {major} does not report {file}:{line}"
        );
    }
    let kept = |row: &Row| !handed.contains(&(row.0.clone(), row.2.clone()));
    let mut diff = counted(expected.iter().filter(|row| kept(row)).cloned());
    for (row, count) in counted(found.into_iter().filter(|row| kept(row))) {
        *diff.entry(row).or_insert(0) -= count;
    }
    let missed: Vec<_> = diff.iter().filter(|(_, count)| **count > 0).collect();
    let extra: Vec<_> = diff.iter().filter(|(_, count)| **count < 0).collect();
    assert!(
        missed.is_empty() && extra.is_empty(),
        "javac {major}: missed {missed:?}, extra {extra:?}"
    );
    assert!(expected.len() > 200);
}

/// The annotations of Lombok as class files, which a build has on its class path.
fn lombok_api(jdk: &Path, to: &Path) {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/javac-lint-lombok-api/lombok");
    let folders = [
        from.clone(),
        from.join("extern/slf4j"),
        from.join("extern/java"),
        from.join("experimental"),
    ];
    let files = folders
        .iter()
        .flat_map(|folder| std::fs::read_dir(folder).expect("folder"))
        .map(|entry| entry.expect("entry").path());
    let sources: Vec<PathBuf> = files
        .filter(|file| file.extension().is_some_and(|extension| extension == "java"))
        .collect();
    let status = Command::new(jdk.join("bin").join("javac"))
        .arg("-d")
        .arg(to)
        .args(sources)
        .status()
        .expect("javac runs");
    assert!(status.success());
}

#[test]
fn lombok_sources_differ_from_the_lint_compile_only_where_listed() {
    let Some(jdk) = jdk_of(21) else {
        assert!(std::env::var_os("CI").is_none(), "no JDK 21");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let api = std::env::temp_dir().join(format!("nitpicker-engine-javac-lint-lombok-{}", std::process::id()));
    lombok_api(&jdk, &api);
    let classes = root.join("fixtures/javac-lint-lombok-classes");
    let (api_path, classes_path) = (api.to_str().expect("path"), classes.to_str().expect("path"));
    let flags = [
        "--lombok",
        "--lombok-version",
        "1.18.46",
        "--classpath",
        api_path,
        "--classes",
        classes_path,
    ];
    let (found, handed) = found_in(
        &root.join("fixtures/javac-lint").join(LOMBOK),
        LOMBOK,
        (&jdk, 21),
        &flags,
    );
    let _ = std::fs::remove_dir_all(&api);
    let expected: Vec<Row> =
        serde_json::from_str(&std::fs::read_to_string(root.join("expected/javac-lint-lombok.json")).expect("expected"))
            .expect("rows");
    let answered = |row: &Row| !handed.contains(&(row.0.clone(), row.2.clone()));
    let (expected, found): (BTreeSet<Row>, BTreeSet<Row>) = (
        expected.into_iter().filter(answered).collect(),
        found.into_iter().filter(answered).collect(),
    );
    let shown = |(file, line, rule, text): &Row| format!("{file}:{line} {rule} {text}");
    let mut differences: Vec<String> = handed
        .iter()
        .map(|(file, rule)| format!("handed back: {file} {rule}"))
        .collect();
    differences.extend(expected.difference(&found).map(|row| format!("missed: {}", shown(row))));
    differences.extend(found.difference(&expected).map(|row| format!("extra: {}", shown(row))));
    println!(
        "javac-lint with Lombok, {} of {} rows equal:\n{}",
        expected.intersection(&found).count(),
        expected.len(),
        differences.join("\n")
    );
    assert_eq!(differences, LOMBOK_DIFFERENCES);
}

/// Whether the engine hands back the calls of a compiled method whose parameter types javac prints with annotations.
fn hands_back_printed(major: u32) -> Option<bool> {
    let jdk = jdk_of(major)?;
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/javac-lint/inferred");
    let classes = std::env::temp_dir().join(format!(
        "nitpicker-engine-javac-lint-marks-{major}-{}",
        std::process::id()
    ));
    let sources = ["Gone", "Old", "Marked"].map(|name| case.join("lib").join(name).with_extension("java"));
    let compiled = Command::new(jdk.join("bin/javac"))
        .args(["-nowarn", "-d"])
        .arg(&classes)
        .args(sources)
        .status()
        .expect("javac runs");
    assert!(compiled.success());
    let (_, handed) = found_in(
        &case.join("v"),
        "v",
        (&jdk, major),
        &["--classpath", classes.to_str().expect("path")],
    );
    let _ = std::fs::remove_dir_all(&classes);
    Some(
        ["Printed", "PrintedInside"]
            .iter()
            .all(|name| handed.contains(&(format!("v/{name}.java"), "removal".to_string()))),
    )
}

#[test]
fn javac_prints_the_annotations_of_a_compiled_parameter_type_from_22_on() {
    assert_ne!(hands_back_printed(21), Some(true));
    assert_ne!(hands_back_printed(25), Some(false));
}
