//! `SwallowedRollback` (#5931): shapes where the code does not show that the transaction is lost, next to the closest
//! ones where it does. Every line of `shapes` that ends in `// reported` is one finding, and no other line is. The
//! stubs stand for the libraries; a jar made of them with the manifest of `spring-tx` stands for one version of it.
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

const REPORTED: &str = "// reported";

struct Built {
    root: PathBuf,
    rows: Vec<Value>,
}

fn run(command: &mut Command) {
    let done = command.output().unwrap_or_else(|error| panic!("{command:?}: {error}"));
    assert!(
        done.status.success(),
        "{command:?}\n{}",
        String::from_utf8_lossy(&done.stderr)
    );
}

fn sources(folder: &str) -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/swallowed_rollback")
        .join(folder);
    let files = walkdir::WalkDir::new(root)
        .into_iter()
        .filter_map(Result::ok)
        .map(walkdir::DirEntry::into_path);
    files
        .filter(|file| file.extension().is_some_and(|extension| extension == "java"))
        .collect()
}

/// The findings in the classes of the folder, with this on the class path. `name` keeps the runs apart.
fn findings(root: &Path, classes: &str, name: &str, library: &Path) -> Vec<Value> {
    let (input, output) = (root.join(format!("{name}.txt")), root.join(format!("{name}.json")));
    let text = format!(
        "main {}\nclasspath {}\n",
        root.join(classes).display(),
        library.display()
    );
    std::fs::write(&input, text).expect("input");
    let mut engine = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    run(engine
        .args(["effects", "--input"])
        .arg(&input)
        .arg("--output")
        .arg(&output));
    let report: Value = serde_json::from_str(&std::fs::read_to_string(&output).expect("report")).expect("json");
    let violations = report["violations"].as_array().expect("rows").iter();
    let own = |row: &&Value| {
        row["rule"] == "SwallowedRollback" && !row["className"].as_str().unwrap_or_default().starts_with("shop.")
    };
    violations.filter(own).cloned().collect()
}

fn built() -> &'static Built {
    static BUILT: OnceLock<Built> = OnceLock::new();
    BUILT.get_or_init(|| {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-swallowed-rollback-shapes");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("work folder");
        let stubs = root.join("stubs");
        run(Command::new("javac")
            .args(["-proc:none", "-d"])
            .arg(&stubs)
            .args(sources("stubs")));
        let mut javac = Command::new("javac");
        javac
            .args(["-g", "-proc:none", "-cp"])
            .arg(&stubs)
            .arg("-d")
            .arg(root.join("shapes"));
        for folder in ["shapes", "cases/shop", "cases/notes"] {
            javac.args(sources(folder));
        }
        run(&mut javac);
        let rows = findings(&root, "shapes", "plain", &stubs);
        Built { root, rows }
    })
}

/// The methods with a finding when the stubs are packed as this version of `spring-tx`.
fn with_spring(version: &str) -> BTreeSet<String> {
    let root = &built().root;
    let (manifest, jar) = (
        root.join(format!("{version}.mf")),
        root.join(format!("spring-tx-{version}.jar")),
    );
    let text = format!("Implementation-Title: spring-tx\nImplementation-Version: {version}\n");
    std::fs::write(&manifest, text).expect("manifest");
    run(Command::new("jar")
        .arg("cfm")
        .arg(&jar)
        .arg(&manifest)
        .arg("-C")
        .arg(root.join("stubs"))
        .arg("."));
    let rows = findings(root, "shapes", version, &jar);
    methods(&rows)
}

fn methods(rows: &[Value]) -> BTreeSet<String> {
    rows.iter()
        .map(|row| row["method"].as_str().unwrap_or_default().to_string())
        .collect()
}

/// The methods with a finding in an application of its own, with other transaction managers.
fn with_managers(setup: &str) -> BTreeSet<String> {
    let root = &built().root;
    let (stubs, folder) = (root.join("stubs"), format!("setups/{setup}"));
    let mut javac = Command::new("javac");
    javac
        .args(["-g", "-proc:none", "-cp"])
        .arg(&stubs)
        .arg("-d")
        .arg(root.join(&folder))
        .args(sources(&folder));
    run(&mut javac);
    methods(&findings(root, &folder, setup, &stubs))
}

fn camel(name: &str) -> String {
    let mut words = name.split('_');
    let first = words.next().unwrap_or_default().to_string();
    words.fold(first, |text, word| text + &word[..1].to_uppercase() + &word[1..])
}

/// Whether a file of the shapes declares the method, so that a silent case cannot pass because its name is wrong.
fn declared(name: &str) -> bool {
    let text = |file: PathBuf| std::fs::read_to_string(file).expect("shape");
    sources("shapes")
        .into_iter()
        .any(|file| text(file).contains(&format!(" {name}(")))
}

/// One test per method of a class of the shapes, with the number of findings in it.
macro_rules! shapes {
    ($module:ident, $class:literal, $count:literal: $($name:ident)*) => {
        mod $module {
            $(#[test]
            fn $name() {
                let name = super::camel(stringify!($name));
                assert!(super::declared(&name), "no shape {name}");
                let method = format!("{}.{name}", $class);
                let found: Vec<_> = super::built().rows.iter().filter(|row| row["method"] == method).collect();
                assert_eq!(found.len(), $count, "{method}: {found:?}");
            })*
        }
    };
}

shapes!(thrown_later, "Answers", 0:
    outcome_set outcome_of_a_helper judged nothing_found nothing_to_require not_done_in_finally fewer_than_all
    kept_in_an_array suppressed_in_one joined_messages code_in_a_switch asserted empty_then_thrown checked
    asked_for_the_mark helper_of_a_helper_throws library_throws thrown_when_it_is_that_one
    ignored_when_of_another_class
);
shapes!(not_thrown_later, "Answers", 1: tolerated ignored_when_it_is_that_one);
shapes!(code_not_shown, "Works", 0:
    one_of_several_steps catch_around_one_of_several_steps own_exception_around_a_lookup
    any_exception_around_a_lookup work_on_another_thread import_one import_row
);
shapes!(code_not_shown_in_a_step, "Works.QuietStep", 0: run);
shapes!(code_shown, "Works", 1: the_only_implementation);
shapes!(other_transaction, "Settings", 0:
    repository_of_another_manager template_of_another_manager no_transaction_at_all bean_of_another_context
    back_to_a_savepoint opened_by_hand lock_not_free query_too_slow
);
shapes!(same_transaction, "Settings", 1: repository_of_the_same_manager query_failed);
shapes!(before_the_proxy, "Settings.AtStart", 0: prepare after_properties_set);
shapes!(version_not_known, "Settings.CallsHidden", 0: method_not_public older_annotation);
shapes!(kept_and_thrown, "Kept", 0:
    result_of_a_catalog_package issue_noted batch_that_finishes batch_closed_by_the_caller failures each_thrown
    first_thrown failure optional_thrown future_joined failed_future helper_that_may_throw_the_failure
    list_thrown_in_the_handler asserted_in_the_handler
);
shapes!(kept_and_thrown_by_the_object, "Batch", 0: flag note);
shapes!(thrown_by_a_helper_in_the_handler, "Handled", 0:
    messages_checked messages_asserted flag_checked result_verified result_that_throws made_result_verified
    own_state_verified strict_helper each_result_throws judged
);
shapes!(thrown_by_the_object_in_the_handler, "Handled.Worker", 0: work);
shapes!(not_thrown_by_a_helper_in_the_handler, "Handled", 1:
    lenient_helper made_result_only_exists field_of_the_same_name
);
shapes!(thrown_behind_an_interface_or_a_function, "Behind", 0:
    only_one_throws only_one_throws_the_known only_one_rolls_back verified_afterwards level_given name_given
    one_of_two_throws function_that_throws or_else reflection_handled
);
shapes!(thrown_by_a_subclass, "Behind.Steps", 0: step);
shapes!(not_thrown_behind_an_interface_or_a_function, "Behind", 1: only_one_is_quiet or_answer);
shapes!(function_not_shown, "Functions", 0:
    or_library or_either function_of_a_field function_of_a_field_in_a_helper
);
shapes!(function_shown, "Functions", 1: or_logged or_handed_on joined_function);
shapes!(kept_and_not_thrown, "Kept", 1:
    notes_only_read each_logged future_with_another_answer created_or_read helper_that_checks_its_text
    helper_that_writes_a_report
);
shapes!(kept_and_not_thrown_by_the_object, "Batch", 1: skip);
shapes!(no_proxy_or_other_failure, "Refs", 0:
    import_one remote_call_is_no_data own_entity_manager own_entity_manager_in_a_helper
);
shapes!(proxy_and_the_same_failure, "Refs", 1:
    add_one constructor_reference remote_call_failed entity_manager_of_the_transaction
);
shapes!(written_at_the_commit, "Saves", 0:
    row_with_its_id row_made_with_its_id loaded_for_a_helper keep loaded_by_another_bean loaded_list
);
shapes!(written_at_once, "Saves", 1: new_row row_made_without_an_id);

#[test]
fn each_finding_is_at_a_marked_line_and_nowhere_else() {
    let marked = |file: PathBuf| {
        let name = file.file_name().expect("name").to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&file).expect("shape");
        let lines = text.lines().enumerate().filter(|(_, line)| line.ends_with(REPORTED));
        lines.map(|(at, _)| (name.clone(), at as u64 + 1)).collect::<Vec<_>>()
    };
    let expected: BTreeSet<_> = sources("shapes").into_iter().flat_map(marked).collect();
    let place = |row: &Value| {
        (
            row["fileName"].as_str().unwrap_or("").to_string(),
            row["line"].as_u64().unwrap_or(0),
        )
    };
    let found: Vec<_> = built().rows.iter().map(place).collect();
    assert_eq!(found.iter().cloned().collect::<BTreeSet<_>>(), expected);
    assert_eq!(found.len(), expected.len(), "a line is reported once: {found:?}");
}

#[test]
fn a_method_that_is_not_public_counts_from_spring_6_on() {
    let method = "Settings.CallsHidden.methodNotPublic";
    assert!(with_spring("6.2.1").contains(method));
    assert!(!with_spring("5.3.31").contains(method));
}

#[test]
fn the_primary_manager_is_the_usual_one_whatever_its_name() {
    let expected = ["Setup.Outer.bothNamed", "Setup.Outer.primaryByItsName"].map(String::from);
    assert_eq!(with_managers("primary"), BTreeSet::from(expected));
}

#[test]
fn a_manager_that_does_not_mark_for_a_joined_call_is_left_out() {
    assert_eq!(with_managers("lenient"), BTreeSet::new());
}

/// Functions that each call a function the code does not show: a rule that took every function of the kind for each
/// of these calls would not finish.
#[test]
fn many_functions_that_call_others_do_not_multiply() {
    let root = &built().root;
    let functions: String = (0..150)
        .map(|at| format!("    Function<String, String> f{at} = s -> next.apply(s);\n"))
        .collect();
    let source = format!(
        "package many;\n\nimport java.util.function.Function;\n\n@org.springframework.stereotype.Service\n\
         public class Many {{\n    shop.Catalog catalog;\n    Function<String, String> next;\n{functions}\n    \
         @org.springframework.transaction.annotation.Transactional\n    public void check(shop.Item item) {{\n        \
         try {{\n            catalog.check(item);\n        }} catch (shop.InvalidItem e) {{\n            \
         next.apply(\"failed\");\n        }}\n    }}\n}}\n"
    );
    let (file, classes) = (root.join("Many.java"), root.join("many"));
    std::fs::write(&file, source).expect("source");
    let mut javac = Command::new("javac");
    javac
        .args(["-g", "-proc:none", "-cp"])
        .arg(root.join("stubs"))
        .arg("-d")
        .arg(&classes)
        .arg(&file);
    run(javac.args(sources("cases/shop")).args(sources("cases/notes")));
    let (done, finished) = std::sync::mpsc::channel();
    let stubs = root.join("stubs");
    std::thread::spawn(move || done.send(findings(&built().root, "many", "many-functions", &stubs)));
    let rows = finished
        .recv_timeout(std::time::Duration::from_secs(60))
        .expect("finished in a minute");
    assert_eq!(methods(&rows), BTreeSet::new());
}
