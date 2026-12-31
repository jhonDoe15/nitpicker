//! UnsafeWildcard on the engine: the rows Error Prone 2.50.0 reports (`expected/errorprone-unsafe-wildcard.json`, from
//! a run of Error Prone on the fixture folders), and the files the engine leaves to Error Prone because a site there
//! takes its type from inference or from a declaration elsewhere that holds an unsafe `? super` argument.
mod handed;
use std::path::{Path, PathBuf};
use std::process::Command;

type Row = (String, u64, u64, String);

fn fixture(folder: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("errorprone-unsafe-wildcard")
        .join(folder)
}

fn compiled(case: &str, library: &Path) -> PathBuf {
    let classes = std::env::temp_dir().join(format!("nitpicker-engine-wildcards-{}-{case}", std::process::id()));
    let mut sources = Vec::new();
    let mut pending = vec![library.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(folder).expect("library").flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                sources.push(path);
            }
        }
    }
    let javac = Path::new(&std::env::var("JAVA_HOME").expect("JAVA_HOME"))
        .join("bin")
        .join("javac");
    assert!(
        Command::new(javac)
            .arg("-d")
            .arg(&classes)
            .args(&sources)
            .env_remove("JAVA_TOOL_OPTIONS")
            .status()
            .expect("javac runs")
            .success()
    );
    classes
}

/// The engine's rows of the check and the files it hands back, relative to the source folder.
fn run(source: &Path, classes: Option<&Path>) -> (Vec<Row>, Vec<String>) {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-wildcards-{}-{}.json",
        std::process::id(),
        RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.arg(source).args(["--rules", "_ErrorProne", "--out"]).arg(&out);
    if let Some(classes) = classes {
        command.arg("--classpath").arg(classes);
    }
    assert!(command.status().expect("engine runs").success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", source.display());
    let relative = |finding: &serde_json::Value| {
        finding["file"]
            .as_str()
            .expect("file")
            .strip_prefix(&prefix)
            .expect("under the source folder")
            .to_string()
    };
    let findings = report["findings"].as_array().expect("findings");
    let mut rows: Vec<Row> = findings
        .iter()
        .filter(|finding| finding["rule"] == "UnsafeWildcard")
        .map(|finding| {
            let message = finding["message"]
                .as_str()
                .expect("message")
                .trim_start_matches("[UnsafeWildcard] ")
                .to_string();
            (
                relative(finding),
                finding["line"].as_u64().expect("line"),
                finding["column"].as_u64().expect("column"),
                message,
            )
        })
        .collect();
    rows.sort();
    let handed = handed::handed_back(&report, &prefix)
        .into_iter()
        .filter(|(_, check)| check == "UnsafeWildcard")
        .map(|(file, _)| file)
        .collect();
    (rows, handed)
}

/// Error Prone's rows for a folder, outside the files the engine hands back.
fn expected(folder: &str, handed: &[String]) -> Vec<Row> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("expected")
        .join("errorprone-unsafe-wildcard.json");
    let rows: Vec<Row> = serde_json::from_str(&std::fs::read_to_string(path).expect("expected")).expect("rows");
    let prefix = format!("{folder}/");
    let mut kept: Vec<Row> = rows
        .into_iter()
        .filter_map(|(file, line, column, message)| {
            Some((file.strip_prefix(&prefix)?.to_string(), line, column, message))
        })
        .filter(|row| !handed.contains(&row.0))
        .collect();
    kept.sort();
    kept
}

fn check(folder: &str, classes: Option<&Path>, handed: &[&str]) {
    let (rows, given) = run(&fixture(folder), classes);
    assert_eq!(
        given,
        handed.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "{folder}: handed back"
    );
    assert_eq!(rows, expected(folder, &given), "{folder}: rows");
}

/// Written sites: supertypes, fields, explicit type arguments, `new`, and the `null` checked against a declared type,
/// a cast, a return type, a lambda's result, a `?:` and a parameter of a method or constructor of the file.
#[test]
fn unsafe_wildcard_reports_written_sites_and_hands_back_inferred_ones() {
    let inferred = [
        "CaptureEqual",
        "CaptureStrict",
        "Diamond",
        "GenericCallNull",
        "HolderUse",
        "Inferred",
        "Probes",
        "Uses",
    ];
    let handed: Vec<String> = inferred.iter().map(|name| format!("w/{name}.java")).collect();
    check("unsafe", None, &handed.iter().map(String::as_str).collect::<Vec<_>>());
}

/// Bounds that are other type variables, generic classes and intersections, nesting, arrays, intersection casts and
/// varargs; a class nested in a generic class and type annotations are printed in ways the engine leaves to Error
/// Prone, and so is a standalone `?:`.
#[test]
fn unsafe_wildcard_prints_types_and_bounds_as_javac_does() {
    check("places", None, &["w/P17.java", "w/P18.java", "w/P22.java"]);
}

/// A file that writes no `super` meets an unsafe argument through a member, a class or a functional interface of
/// another file; only the places that name one go back to Error Prone.
#[test]
fn unsafe_wildcard_follows_declarations_of_other_files() {
    let handed =
        ["U01", "U02", "U03", "U05", "U06", "U07", "U08", "U10", "U11", "U13"].map(|name| format!("u/{name}.java"));
    check("flows", None, &handed.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn unsafe_wildcard_answers_source_classes_without_bounds() {
    check("source-open", None, &["w/Shadowed.java"]);
    let unknown = [
        ("Box.java", "class Box<T extends Missing> {}\n"),
        (
            "Use.java",
            "class Use<U> { Box<? super U> get() { return null; } void use() { java.util.List.of(get()); }}\n",
        ),
    ];
    let (rows, handed) = run_files("source-unknown-bound", &unknown);
    assert_eq!((rows, handed), (Vec::new(), vec!["Use.java".to_string()]));
    let ambiguous = [
        (
            "AB.java",
            "package p; class A { static class Bound {} } class B { static class Bound {} }\n",
        ),
        (
            "Box.java",
            "package p; import static p.A.*; import static p.B.*; class Box<T extends Bound> {}\n",
        ),
        (
            "Use.java",
            concat!(
                "package p; class Use<U> { Box<? super U> get() { return null; } ",
                "void use() { java.util.List.of(get()); }}\n",
            ),
        ),
    ];
    let (rows, handed) = run_files("source-ambiguous-bound", &ambiguous);
    assert_eq!((rows, handed), (Vec::new(), vec!["Use.java".to_string()]));
}

#[test]
fn unsafe_wildcard_keeps_recovered_source_bounds_conservative() {
    let sources = [
        ("Box.java", "class Box<T \\u0065xtends Number> {}\n"),
        ("Api.java", "interface Api<U> { void set7248(Box<? super U> value); }\n"),
        (
            "Use.java",
            "class Use<U> { void use(Api<U> api) { api.set7248(null); } }\n",
        ),
    ];
    let (_, handed) = run_files("source-recovered-bound", &sources);
    assert!(handed.contains(&"Use.java".to_string()), "{handed:?}");
}

#[test]
fn unsafe_wildcard_reports_nothing_when_every_site_keeps_its_bound() {
    check("safe", None, &[]);
}

/// A class path site that keeps its bound, one that names a class the path lacks, and an unsafe one: only the file
/// that calls the method holding it goes back to Error Prone.
#[test]
fn unsafe_wildcard_reads_the_class_path() {
    let library = compiled("safe", &fixture("library"));
    std::fs::remove_file(library.join("lib").join("Gone.class")).expect("class file");
    let (rows, handed) = run(&fixture("uses-library"), Some(&library));
    let _ = std::fs::remove_dir_all(&library);
    assert!(rows.is_empty() && handed.is_empty(), "{rows:?} {handed:?}");
    let library = compiled("unsafe", &fixture("library-unsafe"));
    check("uses-library-unsafe", Some(&library), &["u/UsesLibrary.java"]);
    let _ = std::fs::remove_dir_all(&library);
}

/// Unsafe sites in an interface's static, default and private methods and a class's private members: a private member
/// reaches no file, and a static interface method only files that spell its interface, so only the files that call one
/// go back to Error Prone and the others are answered. An interface whose own name holds a `$` is spelled whole.
#[test]
fn unsafe_wildcard_follows_interface_methods_of_the_class_path() {
    let library = compiled("interface", &fixture("library-interface"));
    let handed = ["Defaults", "Dollar", "OnDemand", "Qualified", "StaticImport"].map(|name| format!("u/{name}.java"));
    check(
        "uses-library-interface",
        Some(&library),
        &handed.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    let _ = std::fs::remove_dir_all(&library);
}

/// Class path sites Error Prone never reports however they are met: a `? super` in a bound of a method's type variable
/// that names the variable itself (`<T extends Prov<? super T, C>>`, a static interface method or a protected method),
/// and `? super B` against the bound B itself. A file that writes `? super L` where L is a class its parameter's bound
/// is no subtype of is answered too. Only the file that passes `null` for a `Box<? super V>` goes back.
#[test]
fn unsafe_wildcard_answers_self_bounds_and_lower_bounds_that_keep_the_bound() {
    let library = compiled("self-bound", &fixture("library-self-bound"));
    check("uses-library-self-bound", Some(&library), &["u/Control.java"]);
    let _ = std::fs::remove_dir_all(&library);
}

fn run_files(case: &str, files: &[(&str, &str)]) -> (Vec<Row>, Vec<String>) {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-wildcards-{}-{case}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    for (name, text) in files {
        std::fs::write(dir.join(name), text).expect("source");
    }
    let found = run(&dir, None);
    let _ = std::fs::remove_dir_all(&dir);
    found
}

/// A method body that writes a site is read, and an escape that spells no wildcard and no name changes nothing. One
/// that spells a `? super` wildcard hides what the run declares, so every file goes back to Error Prone.
#[test]
fn unsafe_wildcard_reads_method_bodies_and_escapes() {
    let base = [
        ("Box.java", "package p;\npublic class Box<T extends Number> {}\n"),
        (
            "Holder.java",
            "package p;\nclass Holder<U> { void m() { Box<? super U> b = null; } }\n",
        ),
        (
            "Accented.java",
            "package p;\nclass Accented { String s = \"caf\\u00e9\"; }\n",
        ),
    ];
    let message = "Cast to wildcard type unsafe: p.Box<? super U> because of type argument 0 with implicit upper bound java.lang.Number";
    let (rows, handed) = run_files("bodies", &base);
    assert_eq!(rows, vec![("Holder.java".to_string(), 2, 49, message.to_string())]);
    assert!(handed.is_empty(), "{handed:?}");
    let plain = [
        base[0],
        base[1],
        (
            "Escaped.java",
            "package p;\nclass Escaped { void m() { Object o = \"\\u0041\"; } }\n",
        ),
    ];
    let (rows, handed) = run_files("plain-escapes", &plain);
    assert_eq!(rows, vec![("Holder.java".to_string(), 2, 49, message.to_string())]);
    assert!(handed.is_empty(), "{handed:?}");
    let escaped = [
        base[0],
        base[1],
        (
            "Escaped.java",
            "package p;\nclass Escaped<U> { java.util.List<\\u003f super U> l; }\n",
        ),
    ];
    let (rows, handed) = run_files("escapes", &escaped);
    assert!(rows.is_empty(), "{rows:?}");
    assert_eq!(handed, ["Box.java", "Escaped.java", "Holder.java"]);
}

/// Class path sites whose parameter bound has type arguments, such as `Obs<? super T>` with `Obs<T extends Enum<T>>`
/// and `T extends Enum<T>`: a variable bounded by the bound's class, or by a subclass of it, and a class type below it
/// keep the bound, in class signatures and abstract interface methods too. A bound that names another variable can take
/// a wildcard argument, as `K<?, Base<?>>` makes `P extends Base<S>` take `Base<?>`. A method's variable can take the
/// raw class through an unchecked call, as can a class's variable bounded by the raw class, so files that meet one go
/// back. A generic abstract method of an interface is met only by name: no lambda implements it.
#[test]
fn unsafe_wildcard_answers_class_path_bounds_with_type_arguments() {
    let library = compiled("bounded", &fixture("library-bounded"));
    check("uses-library-bounded", Some(&library), &[]);
    check("uses-library-bounded-written", Some(&library), &[]);
    let _ = std::fs::remove_dir_all(&library);
    let library = compiled("bounded-unsafe", &fixture("library-bounded-unsafe"));
    check(
        "uses-library-bounded-unsafe",
        Some(&library),
        &[
            "u/RawClass.java",
            "u/Register.java",
            "u/Unchecked.java",
            "u/V.java",
            "u/W.java",
        ],
    );
    let _ = std::fs::remove_dir_all(&library);
}
