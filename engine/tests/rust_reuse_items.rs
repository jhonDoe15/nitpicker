use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const MANIFEST: &str =
    "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nanyhow = \"1\"\n";
const HELPER: &str = "fn entry(line: &str) -> u8 { line.len() as u8 }\n";
const OTHER_HELPER: &str = "fn entry(line: &str) -> u8 { line.trim().len() as u8 }\n";

struct Project(PathBuf);

impl Project {
    fn of(name: &str, files: &[(&str, &str)]) -> Project {
        let root = std::env::temp_dir().join(format!("nitpicker-rust-items-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (file, text) in files {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().expect("folder")).expect("folders");
            std::fs::write(path, text).expect("file");
        }
        Project(root)
    }

    fn units(&self) -> Vec<Value> {
        let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
            .arg("rust-reuse")
            .arg(&self.0)
            .output()
            .expect("engine");
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let text = String::from_utf8(output.stdout).expect("utf8");
        let mut lines: Vec<Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).expect("line"))
            .collect();
        lines.sort_by_key(|line| line["path"].to_string());
        lines
            .iter()
            .flat_map(|line| line["nearDuplicateUnits"].as_array().expect("units").clone())
            .collect()
    }

    fn unit(&self, name: &str) -> Value {
        self.units()
            .into_iter()
            .find(|unit| unit["name"] == name)
            .unwrap_or_else(|| panic!("{name}"))
    }

    fn items(&self, value: &str) -> Vec<Option<String>> {
        let mut found = Vec::new();
        for unit in self.units() {
            placed(&unit["tree"], value, &self.0, &mut found);
        }
        found
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn shown(item: &str, root: &Path) -> String {
    item.replace(&format!("{}/", root.display()), "")
}

fn placed(node: &Value, value: &str, root: &Path, found: &mut Vec<Option<String>>) {
    if node["value"] == value && node["kind"] != "function" {
        found.push(node["item"].as_str().map(|item| shown(item, root)));
    }
    for child in node["children"].as_array().into_iter().flatten() {
        placed(child, value, root, found);
    }
}

fn item(source: &str, value: &str) -> Vec<Option<String>> {
    Project::of(
        &value.replace(|letter: char| !letter.is_alphanumeric(), "-"),
        &[("Cargo.toml", MANIFEST), ("src/lib.rs", source)],
    )
    .items(value)
}

#[test]
fn a_name_carries_the_item_it_stands_for() {
    let cases = [
        (
            "pub fn run() -> u8 { own_helper() }\nfn own_helper() -> u8 { 1 }",
            "own_helper",
            "src/lib.rs::own_helper",
        ),
        (
            "use std::cmp::max;\npub fn run() -> u8 { max(1, 2) }",
            "max",
            "std::cmp::max",
        ),
        (
            "use std::cmp::max as larger;\npub fn run() -> u8 { larger(1, 2) }",
            "larger",
            "std::cmp::max",
        ),
        (
            "pub fn run() { go(core::any::TypeId::of::<u8>()) }",
            "core::any::TypeId::of",
            "std::any::TypeId::of",
        ),
        (
            "use alloc::sync::Arc;\nextern crate alloc;\npub fn run() { go(Arc::new(1)) }",
            "Arc::new",
            "std::sync::Arc::new",
        ),
        (
            "mod text { pub fn lower() {} }\npub fn run() { text::lower() }",
            "text::lower",
            "src/lib.rs::text::lower",
        ),
        (
            "enum Way { Up }\npub fn run() { go(Way::Up) }",
            "Way::Up",
            "src/lib.rs::Way::Up",
        ),
        (
            "const LIMIT: u8 = 1;\npub fn run() -> u8 { LIMIT }",
            "LIMIT",
            "src/lib.rs::LIMIT",
        ),
        (
            "use anyhow::{anyhow, bail};\npub fn run() { anyhow::ensure_all() }",
            "anyhow::ensure_all",
            "anyhow::ensure_all",
        ),
        (
            "struct Form; impl Saved for u8 { type Form = Form;\nfn run(form: Self::Form) {} }",
            "Self::Form",
            "src/lib.rs::Form",
        ),
        (
            "mod inner { fn deep() {}\npub fn run() { deep() } }",
            "deep",
            "src/lib.rs::inner::deep",
        ),
        (
            "mod schema { diesel::table! { users (id) { id -> Int8, } } }\npub fn run() { read(schema::users::id) }",
            "schema::users::id",
            "src/lib.rs::schema::users!::id",
        ),
        (
            "pub fn run() { read(crate::schema::users::id) }",
            "crate::schema::users::id",
            "src/lib.rs::schema~::users::id",
        ),
        (
            "mod render { pub fn table() {}\npub const WIDE: u8 = 1; }\npub fn run() { read(render::WIDE) }",
            "render::WIDE",
            "src/lib.rs::render::WIDE",
        ),
        (
            "struct Way;\nimpl Way { fn own() {}\npub fn run() { Self::own() } }",
            "Self::own",
            "src/lib.rs::Way::own",
        ),
        (
            "struct Way;\nimpl Way { const TOP: u8 = 1;\npub fn run() -> u8 { Self::TOP } }",
            "Self::TOP",
            "src/lib.rs::Way::TOP",
        ),
        (
            "struct Way;\nimpl Way { fn own(&self) {} }\nimpl Way { pub fn run(&self) { self.own() } }",
            "own",
            "src/lib.rs::Way::own",
        ),
    ];
    for (source, value, expected) in cases {
        assert_eq!(item(source, value), [Some(expected.to_string())], "{source}");
    }
}

#[test]
fn a_name_that_cannot_be_placed_carries_none() {
    let cases = [
        ("use crate::missing::*;\npub fn run() { from_a_glob() }", "from_a_glob"),
        ("pub fn run() { fn nested() {} nested() }", "nested"),
        ("pub fn again() -> u8 { again() }", "again"),
        ("pub fn run(given: u8) -> u8 { given }\nconst given: u8 = 1;", "given"),
        ("trait Saved { type Form;\nfn run(form: Self::Form) {} }", "Self::Form"),
        (
            "impl Saved for u8 { type Form = u8;\nfn run(form: Self::Other) {} }",
            "Self::Other",
        ),
        (
            "struct Way;\nimpl Way { pub fn run() { Self::other() } }",
            "Self::other",
        ),
        (
            "struct Way;\nimpl Clone for Way { fn clone(&self) -> Way { Way } }\nimpl Way { pub fn run(&self) { self.clone() } }",
            "clone",
        ),
        (
            "struct Way;\nimpl Way { fn own(&self) {}\npub fn run(&self, other: &Way) { other.own() } }",
            "own",
        ),
        ("struct Way;\nimpl Way { fn again(&self) { self.again() } }", "again"),
    ];
    for (source, value) in cases {
        let found = item(source, value);
        assert!(
            !found.is_empty() && found.iter().all(Option::is_none),
            "{source}: {found:?}"
        );
    }
}

#[test]
fn a_file_no_manifest_covers_places_its_own_items() {
    let caller = |helper: &str| format!("{helper}pub fn run(line: &str) -> u8 {{ entry(line) }}\n");
    let (one, two) = (caller(HELPER), caller(OTHER_HELPER));
    let project = Project::of("bare", &[("one.rs", &one), ("two.rs", &two)]);

    assert_eq!(
        project.items("entry"),
        [Some("one.rs::entry".to_string()), Some("two.rs::entry".to_string())]
    );
}

fn same_item(name: &str, one: &str, two: &str) -> bool {
    let root = "mod one;\nmod two;\nmod shared;\n";
    let shared = "pub fn clean(line: &str) -> &str { line.trim() }\n";
    let files = [
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", root),
        ("src/shared.rs", shared),
        ("src/one.rs", one),
        ("src/two.rs", two),
    ];
    let items = Project::of(name, &files).items("entry");
    assert!(items.len() >= 2 && items.iter().all(Option::is_some), "{items:?}");
    items.windows(2).all(|pair| pair[0] == pair[1])
}

#[test]
fn items_with_one_definition_count_as_one_item() {
    let caller = "pub fn run(line: &str) -> u8 { entry(line) }\n";
    let nested = |limit: u8| format!("const LIMIT: u8 = {limit};\nfn entry(_line: &str) -> u8 {{ LIMIT }}\n{caller}");
    let recursive =
        format!("fn entry(line: &str) -> u8 {{ back(line) }}\nfn back(line: &str) -> u8 {{ entry(line) }}\n{caller}");
    let commented = format!("/// Reads one entry.\npub {HELPER}{caller}");
    let plain = format!("{HELPER}{caller}");
    let cases = [
        ("same", plain.clone(), commented, true),
        ("other-body", plain.clone(), format!("{OTHER_HELPER}{caller}"), false),
        ("same-inner", nested(1), nested(1), true),
        ("other-inner", nested(1), nested(2), false),
        (
            "other-attribute",
            plain.clone(),
            format!("#[cfg(unix)]\n{plain}"),
            false,
        ),
        ("same-circle", recursive.clone(), recursive, true),
        (
            "one-import",
            format!("use crate::shared::clean as entry;\n{caller}"),
            format!("use super::shared::clean as entry;\n{caller}"),
            true,
        ),
    ];
    for (name, one, two, expected) in cases {
        assert_eq!(same_item(name, &one, &two), expected, "{name}");
    }
}

#[test]
fn members_of_two_types_with_one_definition_count_as_one_item() {
    let queue = |name: &str, body: &str| {
        format!(
            "struct {name};\nimpl {name} {{\n    fn entry(&self) -> u8 {{ {body} }}\n    pub fn run(&self) -> u8 {{ self.entry() }}\n}}\n"
        )
    };
    let batch = queue("Batch", "1");

    assert!(same_item("member-same", &batch, &queue("Task", "1")));
    assert!(!same_item("member-other", &batch, &queue("Task", "2")));
}

#[test]
fn shared_state_of_two_modules_is_never_one_item() {
    let module =
        "static entry: std::sync::Mutex<u8> = std::sync::Mutex::new(0);\npub fn run() -> u8 { read(&entry) }\n";

    assert!(!same_item("state", module, module));
}

#[test]
fn two_binaries_have_their_own_items() {
    let binary = |helper: &str| format!("{helper}fn main() {{ entry(\"\"); }}\n");
    let (one, two) = (binary(HELPER), binary(OTHER_HELPER));
    let project = Project::of(
        "binaries",
        &[
            ("Cargo.toml", MANIFEST),
            ("src/bin/one.rs", &one),
            ("src/bin/two.rs", &two),
        ],
    );

    assert_eq!(
        project.items("entry"),
        [
            Some("src/bin/one.rs::entry".to_string()),
            Some("src/bin/two.rs::entry".to_string())
        ]
    );
}

#[test]
fn a_conversion_names_the_types_it_goes_between() {
    let source = "struct Row; struct Shop;\nimpl From<Row> for Shop { fn from(row: Row) -> Self { Shop } }\nimpl From<Shop> for u8 { fn from(shop: Shop) -> Self { 1 } }\nimpl Into<String> for Shop { fn into(self) -> String { text() } }\nimpl Shop { fn plain(&self) -> u8 { 1 } }\nimpl Clone for Shop { fn clone(&self) -> Self { Shop } }\n";
    let project = Project::of("conversions", &[("Cargo.toml", MANIFEST), ("src/lib.rs", source)]);
    let units = project.units();
    let between: Vec<Value> = units
        .iter()
        .map(|unit| {
            let converts = &unit["converts"];
            let side = |side: &str| converts[side]["item"].as_str().map(|item| shown(item, &project.0));
            serde_json::json!([side("from"), side("to"), converts["foreign"]])
        })
        .collect();

    assert_eq!(
        between,
        [
            serde_json::json!(["src/lib.rs::Row", "src/lib.rs::Shop", false]),
            serde_json::json!(["src/lib.rs::Shop", "u8", true]),
            serde_json::json!(["src/lib.rs::Shop", "std::string::String", true]),
            serde_json::json!([null, null, null]),
            serde_json::json!([null, null, null]),
        ]
    );
    assert_eq!(project.unit("Shop::plain")["converts"], Value::Null);
}
