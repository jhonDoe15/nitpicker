use serde_json::Value;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const FIXTURE: &str = "tests/fixtures/code-model-typescript";

fn files(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("fixture folder") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                folders.push(path);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "ts" || extension == "tsx")
            {
                let relative = path.strip_prefix(root).expect("inside the fixture");
                found.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found.sort();
    found
}

static RUNS: AtomicUsize = AtomicUsize::new(0);

fn model() -> Value {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let work = std::env::temp_dir().join(format!("nitpicker-engine-code-model-ts-{}-{run}", std::process::id()));
    std::fs::create_dir_all(&work).expect("temporary folder");
    let root = std::path::absolute(FIXTURE).expect("fixture");
    let list = work.join("files.txt");
    std::fs::write(&list, files(&root).join("\n")).expect("file list");
    let out = work.join("context.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["context", "--language", "typescript", "--out"])
        .arg(&out)
        .arg("--project")
        .arg(&root)
        .arg("--files")
        .arg(&list)
        .arg("--packages")
        .arg(root.join("packages.json"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let model = serde_json::from_str(&std::fs::read_to_string(&out).expect("output")).expect("json");
    std::fs::remove_dir_all(&work).expect("clean up");
    model
}

fn row<'v>(model: &'v Value, package: &str) -> &'v Value {
    model["depth"]
        .as_array()
        .expect("depth")
        .iter()
        .find(|row| row["package"] == package)
        .expect("package row")
}

fn member<'v>(model: &'v Value, file: &str, name: &str) -> &'v Value {
    model["units"]
        .as_array()
        .expect("units")
        .iter()
        .filter(|units| units["file"] == file)
        .flat_map(|units| units["types"].as_array().expect("types"))
        .flat_map(|owner| owner["members"].as_array().expect("members"))
        .find(|member| member["name"] == name)
        .expect("member")
}

#[test]
fn reports_only_the_folder_that_repeats_what_it_calls() {
    let model = model();
    let shallow: Vec<&str> = model["depth"]
        .as_array()
        .expect("depth")
        .iter()
        .filter(|row| row["shallow"] == true)
        .map(|row| row["package"].as_str().expect("package"))
        .collect();
    assert_eq!(shallow, ["src/services/"]);
    let services = row(&model, "src/services/");
    assert_eq!(services["file"], "src/services/orders.ts");
    assert_eq!(services["interfaceMembers"], 7);
    assert_eq!(services["interface"], 15);
    assert_eq!(services["passThroughs"], 8);
    assert_eq!(row(&model, "src/ui/")["passThroughs"], 0);
}

#[test]
fn takes_a_workspace_package_interface_from_its_entry_files() {
    let model = model();
    let shop = row(&model, "shop");
    assert_eq!(shop["files"], 3);
    assert_eq!(shop["interfaceMembers"], 5);
    let internal = "packages/shop/src/internal/io.ts";
    assert_eq!(member(&model, internal, "open")["visibility"], "exported");
    assert_eq!(member(&model, internal, "read")["visibility"], "hidden");
    assert_eq!(member(&model, internal, "run")["visibility"], "module");
}

#[test]
fn reads_the_shape_of_each_member() {
    let model = model();
    let orders = "src/services/orders.ts";
    assert_eq!(member(&model, orders, "constructor")["shape"], "accessor");
    assert_eq!(member(&model, orders, "save")["shape"], "pass-through");
    assert_eq!(member(&model, orders, "stamp")["visibility"], "hidden");
    assert_eq!(member(&model, "src/store/repo.ts", "rows")["shape"], "constant");
    assert_eq!(member(&model, "src/ui/Title.tsx", "Title")["shape"], "body");
}

#[test]
fn judges_a_package_whose_entry_exports_nothing_by_folder() {
    let model = model();
    assert_eq!(row(&model, "packages/app/src/jobs/")["interfaceMembers"], 1);
    assert!(
        model["depth"]
            .as_array()
            .expect("depth")
            .iter()
            .all(|row| row["package"] != "app")
    );
}

#[test]
fn leaves_a_package_with_unknown_entries_unjudged() {
    let model = model();
    let rows = model["depth"].as_array().expect("depth");
    assert!(
        rows.iter()
            .all(|row| row["package"] != "built" && row["package"] != "packages/built/src/")
    );
}

#[test]
fn counts_the_statements_inside_a_curried_function() {
    let model = model();
    assert_eq!(member(&model, "src/curried/guards.ts", "guard")["statements"], 5);
}

#[test]
fn hands_back_a_file_the_parser_rejects() {
    let model = model();
    assert_eq!(model["handBacks"][0]["file"], "src/broken/broken.ts");
    assert!(
        model["depth"]
            .as_array()
            .expect("depth")
            .iter()
            .all(|row| row["package"] != "src/broken/")
    );
}
