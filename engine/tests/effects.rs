//! The effects analysis against what the Java pass gave before it was removed (#3160). The expected files are its
//! report and its dump of the flow facts (loops, function objects, summaries, operand producers) for the same
//! inputs, written when the two were compared; a deliberate change to the analysis now updates them by hand.
//! `fixtures/effects/classes` is `fixtures/effects/src` compiled with
//! `javac -g -proc:none --release 21`, one folder at a time: `stubs`, then `library`, then `module`.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn classes(folder: &str) -> String {
    root()
        .join("tests/fixtures/effects/classes")
        .join(folder)
        .to_str()
        .expect("text")
        .to_string()
}

fn work(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects").join(name);
    std::fs::create_dir_all(&folder).expect("work folder");
    folder
}

fn engine(arguments: &[&str]) -> String {
    let binary = env!("CARGO_BIN_EXE_nitpicker-engine");
    let run = Command::new(binary)
        .arg("effects")
        .args(arguments)
        .output()
        .expect("engine runs");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    String::from_utf8(run.stderr).expect("text")
}

fn expected(file: &str) -> String {
    std::fs::read_to_string(root().join("tests/expected/effects").join(file)).expect("expected file")
}

fn assert_report(expected_file: &str, found: &Path) {
    let wanted: Value = serde_json::from_str(&expected(expected_file)).expect("json");
    let report: Value = serde_json::from_str(&std::fs::read_to_string(found).expect("report")).expect("json");
    for member in [
        "classes",
        "skipped",
        "unreadableLibraries",
        "unresolved",
        "degraded",
        "covered",
        "violations",
    ] {
        assert_eq!(wanted[member], report[member], "{expected_file}: {member}");
    }
}

fn assert_dump(expected_file: &str, found: &Path) {
    let (wanted, dump) = (expected(expected_file), std::fs::read_to_string(found).expect("dump"));
    let different = wanted
        .lines()
        .zip(dump.lines())
        .position(|(wanted, found)| wanted != found);
    if let Some(line) = different {
        let (java, engine) = (wanted.lines().nth(line).unwrap(), dump.lines().nth(line).unwrap());
        panic!("{expected_file} line {}:\n java:   {java}\n engine: {engine}", line + 1);
    }
    assert_eq!(
        wanted.lines().count(),
        dump.lines().count(),
        "{expected_file}: number of lines"
    );
}

fn module_input() -> String {
    let (module, stubs, library) = (classes("module"), classes("stubs"), classes("library"));
    let resources = root().join("tests/fixtures/effects/resources");
    format!(
        "main {module}\nclasspath {stubs}\nclasspath {library}\ndependency {library}\nresources {}\n",
        resources.display()
    )
}

#[test]
fn a_module_with_a_dependency_equals_the_java_pass() {
    let folder = work("module");
    let (input, output, dump) = (
        folder.join("input.txt"),
        folder.join("effects.json"),
        folder.join("dump.txt"),
    );
    std::fs::write(&input, module_input()).expect("input");
    let text = |path: &Path| path.to_str().unwrap().to_string();
    engine(&[
        "--input",
        &text(&input),
        "--output",
        &text(&output),
        "--dump",
        &text(&dump),
    ]);
    assert_report("module.json", &output);
    assert_dump("module.dump", &dump);
}

#[test]
fn a_build_of_two_modules_equals_one_run_of_the_java_pass_for_each() {
    let folder = work("build");
    let path = |name: &str| folder.join(name).to_str().unwrap().to_string();
    let request = serde_json::json!({ "modules": [
        { "id": ":library", "main": [classes("library")], "classpath": [classes("stubs")],
          "output": path("library.json"), "dump": path("library.dump") },
        { "id": ":shop", "main": [classes("module")], "classpath": [classes("stubs"), classes("library")],
          "dependency": [classes("library")], "resources": [root().join("tests/fixtures/effects/resources")],
          "output": path("module.json"), "dump": path("module.dump") },
    ] });
    std::fs::write(folder.join("request.json"), request.to_string()).expect("request");
    engine(&[&path("request.json")]);
    for name in ["library", "module"] {
        assert_report(&format!("{name}.json"), &folder.join(format!("{name}.json")));
        assert_dump(&format!("{name}.dump"), &folder.join(format!("{name}.dump")));
    }
}

#[test]
fn the_rows_keep_the_order_of_the_java_pass() {
    let folder = work("order");
    let (input, output) = (folder.join("input.txt"), folder.join("effects.json"));
    std::fs::write(&input, module_input()).expect("input");
    engine(&["--input", input.to_str().unwrap(), "--output", output.to_str().unwrap()]);
    let text = std::fs::read_to_string(&output).expect("report");
    let report: Value = serde_json::from_str(&text).expect("json");
    let rows = report["covered"]
        .as_array()
        .into_iter()
        .chain(report["violations"].as_array())
        .flatten();
    let forms: Vec<&str> = rows.filter_map(|row| row["form"].as_str()).collect();
    for form in ["loop", "concurrent", "later", "reduce"] {
        assert!(forms.contains(&form), "no row of form {form}");
    }
    let members = [
        "classes",
        "skipped",
        "unreadableLibraries",
        "unresolved",
        "degraded",
        "covered",
        "violations",
    ];
    let place = |member: &&str| text.find(&format!("\"{member}\":")).expect("member");
    let places: Vec<usize> = members.iter().map(place).collect();
    assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "{places:?}");
}

#[test]
fn every_data_rule_reports_one_fixture_and_leaves_its_twin_alone() {
    let folder = work("data");
    let (input, output) = (folder.join("input.txt"), folder.join("effects.json"));
    std::fs::write(&input, module_input()).expect("input");
    engine(&["--input", input.to_str().unwrap(), "--output", output.to_str().unwrap()]);
    let report: Value = serde_json::from_str(&std::fs::read_to_string(&output).expect("report")).expect("json");
    let rows: Vec<(&str, &str)> = report["violations"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| (row["rule"].as_str().unwrap_or(""), row["method"].as_str().unwrap_or("")))
        .collect();
    let cases = [
        (
            "LazyRelationInLoop",
            "Customers.purchasesPerCustomer",
            "Customers.fetchedPurchases",
        ),
        (
            "GraphqlFieldPerParent",
            "Resolvers.purchases",
            "Resolvers.accountPurchases",
        ),
        ("ReactiveLookupPerElement", "Resolvers.lookups", "Resolvers.batched"),
        ("RowsChangedInMemory", "Customers.rename", "Customers.renameAndLog"),
        ("EntityLoadedForOneColumn", "Customers.emails", "Customers.labels"),
        ("EntityLoadedForExistence", "Customers.known", "Customers.countPlusOne"),
        ("SoftDeleteFilterMissing", "Tickets.titled", "Tickets.open"),
        ("DeletedItemInMemory", "Tickets.lengths", "Tickets.titles"),
        ("HandlerWithoutAuth", "Handlers.open", "Handlers.secured1"),
    ];
    for (rule, reported, silent) in cases {
        assert!(rows.contains(&(rule, reported)), "{rule} does not report {reported}");
        assert!(!rows.contains(&(rule, silent)), "{rule} reports {silent}");
    }
}

#[test]
fn methods_with_jsr_are_analysed_like_the_java_pass() {
    let folder = work("old");
    let (input, output, dump) = (
        folder.join("input.txt"),
        folder.join("effects.json"),
        folder.join("dump.txt"),
    );
    let classes = root().join("tests/fixtures/bytecode/classes");
    std::fs::write(
        &input,
        format!(
            "main {}\nclasspath {}\n",
            classes.join("made").display(),
            classes.display()
        ),
    )
    .expect("input");
    let text = |path: &Path| path.to_str().unwrap().to_string();
    engine(&[
        "--input",
        &text(&input),
        "--output",
        &text(&output),
        "--dump",
        &text(&dump),
    ]);
    let facts = std::fs::read_to_string(&dump).expect("dump");
    assert!(
        facts
            .lines()
            .any(|line| line.contains("cleanup(I)I") && line.ends_with("analyzed=1")),
        "{facts}"
    );
    let report = std::fs::read_to_string(&output).expect("report");
    assert!(
        report.contains(r#""detail":"Subroutines.load|Items.findById()""#),
        "{report}"
    );
}
