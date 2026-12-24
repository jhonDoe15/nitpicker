use serde_json::Value;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

pub struct Owners(Value);

pub fn owners(language: &str, file: &str, source: &str) -> Owners {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let work = std::env::temp_dir().join(format!("nitpicker-engine-state-{}-{run}", std::process::id()));
    std::fs::create_dir_all(&work).expect("temporary folder");
    std::fs::write(work.join(file), source).expect("source");
    let list = work.join("files.txt");
    std::fs::write(&list, file).expect("file list");
    let out = work.join("state.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["state", "--language", language, "--out"])
        .arg(&out)
        .arg("--project")
        .arg(&work)
        .arg("--files")
        .arg(&list)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let state: Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("output")).expect("json");
    std::fs::remove_dir_all(&work).expect("clean up");
    Owners(state["files"][0]["owners"].clone())
}

fn named<'v>(list: &'v Value, name: &str) -> &'v Value {
    let found = list.as_array().expect("list").iter().find(|item| item["name"] == name);
    found.unwrap_or_else(|| panic!("no {name} in {list}"))
}

impl Owners {
    pub fn owner(&self, name: &str) -> &Value {
        named(&self.0, name)
    }

    pub fn field(&self, owner: &str, field: &str) -> &Value {
        named(&self.owner(owner)["fields"], field)
    }

    pub fn method(&self, owner: &str, method: &str) -> &Value {
        named(&self.owner(owner)["methods"], method)
    }

    pub fn writes(&self, owner: &str, field: &str) -> Vec<&Value> {
        let writes = self.owner(owner)["writes"].as_array().expect("writes");
        writes.iter().filter(|write| write["field"] == field).collect()
    }

    pub fn groups(&self, owner: &str, method: &str) -> Vec<String> {
        let writes = &self.owner(owner)["writes"];
        let shown = |index: &Value| {
            let write = &writes[index.as_u64().expect("index") as usize];
            let value = &write["value"];
            let class = value["class"].as_str().expect("class");
            format!("{}={class}", write["field"].as_str().expect("field"))
        };
        let groups = self.method(owner, method)["groups"].as_array().expect("groups");
        let mut found: Vec<String> = groups
            .iter()
            .map(|group| {
                let writes: Vec<String> = group["writes"].as_array().expect("writes").iter().map(shown).collect();
                format!("{}: {}", group["leave"].as_str().expect("leave"), writes.join(" "))
            })
            .collect();
        found.sort();
        found
    }
}
