//! The effects analysis of a whole build: each class is summarised in the view of the module that compiled it.
//! `fixtures/effects/classes/homes` is three modules compiled one after the other with
//! `javac -g -proc:none --release 21`: `client` (a library, not a module) against `stubs`, `store` against both,
//! `helper` against those three, and `caller` against `helper` alone, as a Gradle `implementation` dependency
//! leaves it.
use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

fn classes(folder: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/effects/classes");
    root.join(folder).to_str().expect("text").to_string()
}

fn work(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-homes").join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("work folder");
    folder
}

fn module(folder: &Path, name: &str, main: &str, classpath: &[&str], dependency: &[&str]) -> Value {
    json!({ "id": name, "main": [main], "classpath": classpath, "dependency": dependency,
            "output": folder.join(format!("{name}.json")), "dump": folder.join(format!("{name}.dump")) })
}

/// The rows of each module as `rule method detail`, after one run of the engine over the modules.
fn rows(folder: &Path, modules: &[Value], arguments: &[&str]) -> Vec<Vec<String>> {
    let request = folder.join("request.json");
    std::fs::write(&request, json!({ "modules": modules }).to_string()).expect("request");
    let binary = env!("CARGO_BIN_EXE_nitpicker-engine");
    let run = Command::new(binary).arg("effects").arg(&request).args(arguments).output().expect("engine runs");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let of = |module: &Value| {
        let text = std::fs::read_to_string(module["output"].as_str().expect("path")).expect("report");
        let report: Value = serde_json::from_str(&text).expect("json");
        let row = |row: &Value| format!("{} {}", row["rule"].as_str().unwrap(), row["detail"].as_str().unwrap());
        report["violations"].as_array().expect("rows").iter().map(row).collect()
    };
    modules.iter().map(of).collect()
}

fn three(folder: &Path, helper: &str) -> Vec<Value> {
    let (stubs, client, store) = (classes("stubs"), classes("homes/client"), classes("homes/store"));
    vec![
        module(folder, "caller", &classes("homes/caller"), &[helper], &[helper]),
        module(folder, "helper", &classes("homes/helper"), &[&stubs, &client, &store], &[&store]),
        module(folder, "store", &store, &[&stubs, &client], &[]),
    ]
}

const DIRECT: &str = "IoCallInLoop Caller.all|Helper.fetch()>Client.getForObject()";
const THROUGH: &str = "IoCallInLoop Caller.allStored|Helper.stored()>Store.load()>Client.getForObject()";

#[test]
fn a_helper_does_io_through_a_library_only_its_own_module_sees() {
    let folder = work("library");
    let found = rows(&folder, &three(&folder, &classes("homes/helper")), &[]);
    assert_eq!(found[0], vec![DIRECT.to_string(), THROUGH.to_string()]);
    assert!(found[1].is_empty() && found[2].is_empty(), "{found:?}");
}

/// A client named like an I/O client in a module this one depends on, whose body calls only the JDK, does no I/O
/// (#4531); one whose body calls a library is left unknown.
#[test]
fn a_client_of_another_module_that_calls_only_the_jdk_is_recorded_as_no_io() {
    let folder = work("named");
    rows(&folder, &three(&folder, &classes("homes/helper")), &[]);
    let text = std::fs::read_to_string(folder.join("helper.json")).expect("report");
    let report: Value = serde_json::from_str(&text).expect("json");
    let covered = report["covered"].as_array().expect("covered");
    let exempt: Vec<i64> =
        covered.iter().filter(|row| row["kind"] == "none").filter_map(|row| row["line"].as_i64()).collect();
    assert_eq!(exempt, vec![11], "{covered:?}");
}

#[test]
fn every_module_on_its_own_misses_it_as_the_java_pass_does() {
    let folder = work("consumer");
    let found = rows(&folder, &three(&folder, &classes("homes/helper")), &["--debug", "effects-view=consumer"]);
    assert!(found.iter().all(Vec::is_empty), "{found:?}");
}

#[test]
fn the_result_does_not_depend_on_the_number_of_threads() {
    let folder = work("threads");
    let modules = three(&folder, &classes("homes/helper"));
    let files = ["caller.json", "caller.dump", "helper.json", "helper.dump", "store.json", "store.dump"];
    let request = folder.join("request.json");
    std::fs::write(&request, json!({ "modules": modules }).to_string()).expect("request");
    let with = |threads: &str| {
        let mut engine = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
        let run = engine.arg("effects").arg(&request).env("RAYON_NUM_THREADS", threads).output().expect("runs");
        assert!(run.status.success());
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).expect("file");
        let written = files.map(read);
        files.iter().for_each(|name| std::fs::remove_file(folder.join(name)).expect("removed"));
        written
    };
    assert_eq!(with("8"), with("1"));
}

#[test]
fn a_dependency_is_read_as_its_own_module_saw_it() {
    let folder = work("as-seen");
    let (helper, client, stubs) = (classes("homes/helper"), classes("homes/client"), classes("stubs"));
    let modules = [
        module(&folder, "caller", &classes("homes/caller"), &[&helper, &client, &stubs], &[&helper]),
        module(&folder, "helper", &helper, &[], &[]),
    ];
    assert!(rows(&folder, &modules, &[])[0].is_empty());
    let alone = rows(&folder, &modules, &["--debug", "effects-view=consumer"]);
    assert_eq!(alone[0], vec![DIRECT.to_string()]);
}

fn jar(file: &Path, entries: &[(&str, Vec<u8>)]) {
    let mut packed = zip::ZipWriter::new(std::fs::File::create(file).expect("jar"));
    for (name, bytes) in entries {
        packed.start_file(*name, zip::write::SimpleFileOptions::default()).expect("entry");
        packed.write_all(bytes).expect("bytes");
    }
    packed.finish().expect("jar");
}

#[test]
fn a_jar_class_that_differs_from_the_class_of_the_module_is_not_read_from_its_analysis() {
    let folder = work("stale");
    let (helper, client, stubs) = (classes("homes/helper"), classes("homes/client"), classes("stubs"));
    let mut bytes = std::fs::read(classes("homes/helper/d/Helper.class")).expect("class");
    let file = String::from_utf8_lossy(&bytes).find("Helper.java").expect("source file name");
    bytes[file] = b'h';
    let old = folder.join("helper-old.jar");
    jar(&old, &[("d/Helper.class", bytes)]);
    let old = old.to_str().unwrap();
    let modules = [
        module(&folder, "caller", &classes("homes/caller"), &[old, &client, &stubs], &[old]),
        module(&folder, "helper", &helper, &[], &[]),
    ];
    assert_eq!(rows(&folder, &modules, &[])[0], vec![DIRECT.to_string()]);
}

#[test]
fn a_jar_that_packs_a_module_with_other_classes_reads_the_module_from_its_analysis() {
    let folder = work("jar");
    let packed = folder.join("helper-all.jar");
    let read = |file: &str| std::fs::read(classes(file)).expect("class");
    let entries = [
        ("d/Helper.class", read("homes/helper/d/Helper.class")),
        ("shaded/Lookup.class", read("library/lib/Lookup.class")),
    ];
    jar(&packed, &entries);
    let found = rows(&folder, &three(&folder, packed.to_str().unwrap()), &[]);
    assert_eq!(found[0], vec![DIRECT.to_string(), THROUGH.to_string()]);
    let dump = std::fs::read_to_string(folder.join("caller.dump")).expect("dump");
    assert!(dump.contains("M d/Helper.fetch(Ljava/lang/String;)Ljava/lang/Object; ext=1"), "{dump}");
}

#[test]
fn a_dependency_no_module_of_the_run_compiled_is_analysed_by_the_module_that_uses_it() {
    let folder = work("alone");
    let (helper, store) = (classes("homes/helper"), classes("homes/store"));
    let (client, stubs) = (classes("homes/client"), classes("stubs"));
    let libraries = [&helper, &store, &client, &stubs].map(|entry| entry.as_str());
    let caller = module(&folder, "caller", &classes("homes/caller"), &libraries, &[&helper, &store]);
    let found = rows(&folder, &[caller], &[]);
    assert_eq!(found[0], vec![DIRECT.to_string(), THROUGH.to_string()]);
}

#[test]
fn modules_that_depend_on_each_other_are_still_all_analysed() {
    let folder = work("cycle");
    let (stubs, client) = (classes("stubs"), classes("homes/client"));
    let (helper, store) = (classes("homes/helper"), classes("homes/store"));
    let modules = [
        module(&folder, "helper", &helper, &[&stubs, &client, &store], &[&store]),
        module(&folder, "store", &store, &[&stubs, &client, &helper], &[&helper]),
        module(&folder, "caller", &classes("homes/caller"), &[&helper], &[&helper]),
    ];
    let found = rows(&folder, &modules, &[]);
    assert_eq!(found[2], vec![DIRECT.to_string(), THROUGH.to_string()]);
}

#[test]
fn an_unknown_view_is_a_usage_error() {
    let binary = env!("CARGO_BIN_EXE_nitpicker-engine");
    let folder = work("usage");
    std::fs::write(folder.join("request.json"), r#"{"modules":[]}"#).expect("request");
    let request = folder.join("request.json");
    let arguments = ["effects", request.to_str().unwrap(), "--debug", "effects-view=other"];
    let run = Command::new(binary).args(arguments).output().expect("engine runs");
    assert_eq!(run.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&run.stderr).contains("effects-view takes consumer"));
}

#[test]
fn classes_and_summaries_are_dropped_after_their_last_reader() {
    let folder = work("stats");
    let stats = folder.join("stats.json");
    let debug = format!("effects-stats={}", stats.display());
    rows(&folder, &three(&folder, &classes("homes/helper")), &["--debug", &debug]);
    let stats: Value = serde_json::from_str(&std::fs::read_to_string(stats).expect("stats")).expect("json");
    let held = |key: &str| -> Vec<u64> {
        let modules = stats["modules"].as_array().expect("modules");
        modules.iter().map(|module| module[key].as_u64().expect("count")).collect()
    };
    assert_eq!(held("summaries"), vec![1, 1, 0]);
    let count = |module: &str| {
        let files = walkdir::WalkDir::new(classes(module)).into_iter().filter_map(Result::ok);
        files.filter(|file| file.path().extension().is_some_and(|kind| kind == "class")).count() as u64
    };
    assert_eq!(held("classes"), vec![count("homes/store"), count("homes/helper"), 0]);
    assert_eq!(stats["decodedAgain"], json!(0));
}
