use super::TestModules;
use crate::rust::crates::listed::Listed;

const MANIFEST: &str = "[package]\nname = \"k\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
const TESTS: &str = "#[cfg(test)]\nmod tests;\n";
const TEST_FILE: &str = "#[path = \"shared.rs\"]\nmod shared;\n#[test]\nfn t() {}\n";
const AGAIN: &str = "#[path = \"../src/shared.rs\"]\nmod shared;\nfn main() {}\n";

/// A source with an `include!`, from a text file: a check of the build reads each `include!` in the engine's own code.
fn including(name: &str) -> &'static str {
    let mut cases = include_str!("cases/including.txt").split("== ");
    cases
        .find_map(|case| case.strip_prefix(name)?.strip_prefix('\n'))
        .expect(name)
}

/// The files of a package that are test code, each asked as a run asks (`of`) and as `--test-files` does (`alone`).
fn held(name: &str, manifest: &str, files: &[(&str, &str)]) -> Vec<String> {
    let root = std::env::temp_dir().join(format!("nitpicker-test-modules-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (path, text) in files
        .iter()
        .chain(&[("Cargo.toml", format!("{MANIFEST}{manifest}").as_str())])
    {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("source");
    }
    let sources = || files.iter().filter(|(path, _)| path.ends_with(".rs"));
    let listed = || {
        sources()
            .map(|(path, _)| Listed::new(root.join(path), path.to_string()))
            .collect::<Vec<_>>()
    };
    let found = [TestModules::of(&listed()), TestModules::alone(listed())];
    let _ = std::fs::remove_dir_all(&root);
    let [of, alone] = found.map(|modules| {
        sources()
            .filter(|(path, _)| modules.holds(&root.join(path)))
            .map(|(path, _)| path.to_string())
            .collect::<Vec<_>>()
    });
    assert_eq!(of, alone, "{name}");
    of
}

/// A package whose `lib.rs` holds `lib` and marks `shared.rs` for tests or not, and whose test file declares it.
fn shared(name: &str, marked: bool, lib: &str, others: &[(&str, &str)]) -> Vec<String> {
    let mark = if marked { "#[cfg(test)]\nmod shared;\n" } else { "" };
    let lib = format!("{TESTS}{mark}{lib}");
    let own = [
        ("src/lib.rs", lib.as_str()),
        ("src/shared.rs", "pub fn all() {}\n"),
        ("src/tests.rs", TEST_FILE),
    ];
    held(&format!("{name}-{marked}"), "", &[&own, others].concat())
}

#[test]
fn a_marked_file_that_test_files_declare_again_is_for_tests() {
    assert_eq!(shared("only-tests", true, "", &[]), ["src/shared.rs", "src/tests.rs"]);
    assert_eq!(shared("unmarked", false, "", &[]), ["src/tests.rs"]);
}

#[test]
fn a_file_that_production_code_uses_is_never_for_tests() {
    let other = ("other/Cargo.toml", "[package]\nname = \"o\"\n");
    let cases: &[(&str, &str, &[(&str, &str)])] = &[
        (
            "build-script",
            "",
            &[("build.rs", "#[path = \"src/shared.rs\"]\nmod shared;\nfn main() {}\n")],
        ),
        ("example", "", &[("examples/demo.rs", AGAIN)]),
        ("bench", "", &[("benches/speed.rs", AGAIN)]),
        (
            "binary",
            "",
            &[(
                "src/bin/tool.rs",
                "#[path = \"../shared.rs\"]\nmod shared;\nfn main() {}\n",
            )],
        ),
        (
            "nested",
            "mod live;\n",
            &[("src/live/mod.rs", "#[path = \"../shared.rs\"]\nmod shared;\n")],
        ),
        ("include", including("include"), &[]),
        ("include-in-macro", including("include-in-macro"), &[]),
        ("include-alone", "", &[("src/bin/tool.rs", including("include-alone"))]),
        ("include-std", including("include-std"), &[]),
        ("include-comment", including("include-comment"), &[]),
        (
            "macro",
            "macro_rules! load { ($($n:ident)*) => { $(pub mod $n;)* } }\nload! { shared }\n",
            &[],
        ),
        (
            "macro-elsewhere",
            "#[macro_use]\nmod load;\nload!(shared);\n",
            &[("src/load.rs", "macro_rules! load { ($n:ident) => { $vis mod $n; } }\n")],
        ),
        (
            "macro-path",
            "macro_rules! at { ($p:literal) => { #[path = $p] mod live; } }\nat!(\"shared.rs\");\n",
            &[],
        ),
        (
            "inline",
            "mod live {\n    #[path = \"../shared.rs\"]\n    mod shared;\n}\n",
            &[],
        ),
        (
            "function",
            "pub fn f() {\n    #[path = \"shared.rs\"]\n    mod live;\n}\n",
            &[],
        ),
        ("cfg-attr", "#[cfg_attr(unix, path = \"shared.rs\")]\nmod live;\n", &[]),
        ("plain", "#[cfg(unix)]\nmod shared;\n", &[]),
        ("dot", "#[path = \"./shared.rs\"]\nmod live;\n", &[]),
        ("raw", "#[path = r\"shared.rs\"]\nmod live;\n", &[]),
        ("raw-hashes", "#[path = r#\"shared.rs\"#]\nmod live;\n", &[]),
        (
            "other-crate",
            "",
            &[
                other,
                ("other/src/lib.rs", "#[path = \"../../src/shared.rs\"]\nmod shared;\n"),
            ],
        ),
    ];
    for (name, lib, others) in cases {
        for marked in [false, true] {
            assert_eq!(
                shared(name, marked, lib, others),
                ["src/tests.rs"],
                "{name}, marked: {marked}"
            );
        }
    }
}

#[test]
fn a_crate_root_and_what_it_declares_are_never_for_tests() {
    let roots = [
        ("src/bin/tool.rs", "src/bin/work.rs", ""),
        (
            "src/tool.rs",
            "src/work.rs",
            "[[bin]]\nname = \"tool\"\npath = \"src/tool.rs\"\n",
        ),
        ("src/main.rs", "src/work.rs", ""),
    ];
    for (at, (root, work, manifest)) in roots.into_iter().enumerate() {
        let path = root.trim_start_matches("src/");
        let again = format!("#[path = \"{path}\"]\nmod tool;\n");
        for (marked, lib) in [
            TESTS.to_string(),
            format!("{TESTS}#[cfg(test)]\n{again}#[cfg(test)]\nmod work;\n"),
        ]
        .iter()
        .enumerate()
        {
            let files = [
                ("src/lib.rs", lib.as_str()),
                ("src/tests.rs", &again),
                (root, "mod work;\nfn main() {}\n"),
                (work, ""),
            ];
            assert_eq!(
                held(&format!("root-{at}-{marked}"), manifest, &files),
                ["src/tests.rs"],
                "{root} {marked}"
            );
        }
    }
}

#[test]
fn a_test_target_outside_the_test_folder_brings_nothing_into_production() {
    let target = |table: &str| format!("[[{table}]]\nname = \"all\"\npath = \"test/all.rs\"\n");
    let lib = "#[cfg(test)]\nmod shared;\n";
    let files = [("src/lib.rs", lib), ("src/shared.rs", ""), ("test/all.rs", AGAIN)];
    assert_eq!(held("target", &target("test"), &files), ["src/shared.rs"]);
    assert!(held("target-binary", &(target("test") + &target("bin")), &files).is_empty());
    let library = "[[test]]\nname = \"all\"\npath = \"src/lib.rs\"\n";
    let files = [
        (
            "src/lib.rs",
            "mod live;\n#[cfg(test)]\n#[path = \"live.rs\"]\nmod again;\n",
        ),
        ("src/live.rs", ""),
    ];
    assert!(held("target-library", library, &files).is_empty());
}

#[test]
fn a_file_reached_by_a_path_finds_its_modules_in_its_own_folder() {
    let lib = "#[path = \"live.rs\"]\nmod moved;\n#[cfg(test)]\nmod shared;\n";
    let live = ("src/live.rs", "mod shared;\n");
    let files = [("src/lib.rs", lib), live, ("src/shared.rs", "")];
    assert!(held("moved", "", &files).is_empty());
    assert!(held("moved-both", "", &[&files[..], &[("src/live/shared.rs", "")]].concat()).is_empty());
    let marked = [
        ("src/lib.rs", "mod live;\nmod shared;\n"),
        ("src/live.rs", "#[cfg(test)]\nmod shared;\n"),
    ];
    let both = [("src/shared.rs", ""), ("src/live/shared.rs", "")];
    assert_eq!(
        held("moved-marked", "", &[marked, both].concat()),
        ["src/live/shared.rs"]
    );
}

#[test]
fn a_file_in_a_test_folder_that_production_code_uses_is_not_for_tests() {
    let files = [
        (
            "src/lib.rs",
            "#[cfg(test)]\nmod tests;\n#[path = \"tests/data.rs\"]\nmod data;\n",
        ),
        ("src/tests/mod.rs", "mod data;\nmod util;\n"),
        ("src/tests/data.rs", ""),
        ("src/tests/util.rs", "mod deep;\n"),
        ("src/tests/util/deep.rs", ""),
    ];
    assert_eq!(
        held("folder", "", &files),
        ["src/tests/mod.rs", "src/tests/util.rs", "src/tests/util/deep.rs"]
    );
}

#[test]
fn what_only_test_builds_use_brings_nothing_into_production() {
    let cases: &[(&str, &str, &[(&str, &str)])] = &[
        (
            "integration",
            "",
            &[
                ("tests/it.rs", AGAIN),
                ("tests/common/mod.rs", including("integration")),
            ],
        ),
        (
            "mock",
            "#[cfg_attr(test, path = \"shared.rs\")]\nmod live;\n",
            &[("src/live.rs", "")],
        ),
        ("test-function", including("test-function"), &[]),
        ("test-module", including("test-module"), &[]),
        (
            "test-macro",
            "macro_rules! t { ($n:ident) => { #[cfg(test)] mod $n; } }\nt!(shared);\n",
            &[],
        ),
        (
            "plain-macro",
            "macro_rules! t { ($n:ident) => { fn $n() {} } }\nt!(shared);\n",
            &[],
        ),
        ("comment", including("comment"), &[]),
    ];
    for (name, lib, others) in cases {
        assert_eq!(
            shared(name, true, lib, others),
            ["src/shared.rs", "src/tests.rs"],
            "{name}"
        );
    }
}
