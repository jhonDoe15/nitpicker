use serde_json::Value;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const FIXTURE: &str = "tests/fixtures/code-model";

fn files(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![root.join("src/main/java")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("fixture folder") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "java") {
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
    let work = std::env::temp_dir().join(format!("nitpicker-engine-code-model-{}-{run}", std::process::id()));
    std::fs::create_dir_all(&work).expect("temporary folder");
    let root = Path::new(FIXTURE);
    let list = work.join("files.txt");
    std::fs::write(&list, files(root).join("\n")).expect("file list");
    let out = work.join("context.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["context", "--language", "java", "--out"])
        .arg(&out)
        .arg("--project")
        .arg(root)
        .arg("--files")
        .arg(&list)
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

fn member<'v>(model: &'v Value, type_name: &str, name: &str) -> &'v Value {
    model["units"]
        .as_array()
        .expect("units")
        .iter()
        .flat_map(|units| units["types"].as_array().expect("types"))
        .filter(|owner| owner["name"] == type_name)
        .flat_map(|owner| owner["members"].as_array().expect("members"))
        .find(|member| member["name"] == name)
        .expect("member")
}

#[test]
fn reports_only_the_layer_that_repeats_the_interface_below_it() {
    let model = model();
    let shallow: Vec<&str> = model["depth"]
        .as_array()
        .expect("depth")
        .iter()
        .filter(|row| row["shallow"] == true)
        .map(|row| row["package"].as_str().expect("package"))
        .collect();
    assert_eq!(shallow, ["shop.billing.impl", "shop.service"]);
    let service = row(&model, "shop.service");
    assert_eq!(service["file"], "src/main/java/shop/service/OrderService.java");
    assert_eq!(service["interfaceMembers"], 6);
    assert_eq!(service["interface"], 14);
    assert_eq!(service["passThroughs"], 5);
    assert_eq!(service["depth"], 0.5);
}

#[test]
fn counts_overloads_once_and_leaves_interfaces_implemented_elsewhere_out() {
    let model = model();
    assert_eq!(row(&model, "shop.api")["interfaceMembers"], 4);
    assert_eq!(row(&model, "shop.store")["thinBodies"], 0);
    assert_eq!(row(&model, "shop.model")["interface"], 0);
}

#[test]
fn counts_overrides_of_an_interface_implemented_only_in_another_package() {
    let model = model();
    let billing = row(&model, "shop.billing.impl");
    assert_eq!(billing["interfaceMembers"], 6);
    assert_eq!(billing["passThroughs"], 4);
    assert_eq!(row(&model, "shop.billing")["interfaceMembers"], 0);
}

#[test]
fn leaves_framework_entry_points_out_of_the_interface() {
    let model = model();
    let web = row(&model, "shop.web");
    assert_eq!(web["interfaceMembers"], 0);
    assert_eq!(web["passThroughs"], 5);
    assert_eq!(member(&model, "OrderController", "find")["entry"], true);
}

#[test]
fn reads_the_shape_of_each_member() {
    let model = model();
    assert_eq!(member(&model, "Customer", "getName")["shape"], "accessor");
    assert_eq!(member(&model, "Customer", "setName")["shape"], "accessor");
    assert_eq!(member(&model, "Customer", "withEmail")["shape"], "factory");
    assert_eq!(member(&model, "Customer", "Customer")["shape"], "accessor");
    assert_eq!(member(&model, "OrderServiceImpl", "find")["shape"], "pass-through");
    assert_eq!(member(&model, "OrderServiceImpl", "count")["shape"], "body");
    assert_eq!(member(&model, "Shop", "STORE")["shape"], "constant");
    assert_eq!(member(&model, "OrderService", "find")["abstract"], true);
    assert_eq!(member(&model, "MemoryOrderStore", "find")["statements"], 4);
    assert_eq!(member(&model, "BillingImpl", "rounded")["shape"], "body");
    assert_eq!(member(&model, "BillingImpl", "scaled")["shape"], "body");
    assert_eq!(member(&model, "BillingImpl", "BillingImpl")["shape"], "accessor");
    assert_eq!(row(&model, "shop.model")["implementation"], 9);
}

#[test]
fn hands_back_a_file_the_grammar_rejects() {
    let model = model();
    assert_eq!(model["handBacks"][0]["file"], "src/main/java/shop/broken/Broken.java");
    assert_eq!(model["handBacks"][0]["reason"], "unparsed");
    assert!(
        model["depth"]
            .as_array()
            .expect("depth")
            .iter()
            .all(|row| row["package"] != "shop.broken")
    );
}
