use super::{ID, UnusedPublicItem};
use crate::engine::FileRule;
use crate::engine::source::SourceFile;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

const PRIVATE: &str = "[package]\nname = \"kit\"\npublish = false\n";

struct Repository(PathBuf);

impl Repository {
    fn of(files: &[(&str, &str)]) -> Repository {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let made = MADE.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("nitpicker-unused-public-{}-{made}", std::process::id()));
        std::fs::create_dir_all(root.join(".git")).expect("folder");
        for (path, text) in files {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
            std::fs::write(path, text).expect("file");
        }
        Repository(root)
    }

    fn reported(&self, checked: &[&str]) -> Vec<String> {
        let rule = UnusedPublicItem::default();
        let mut out = Vec::new();
        for path in checked {
            let path = self.0.join(path);
            let text = std::fs::read_to_string(&path).expect("text");
            let file = SourceFile {
                path: path.to_string_lossy().into_owned(),
                tree: crate::engine::runner::parse_text(&text, &crate::rust::Rust).expect("tree"),
                text,
                names: Default::default(),
                lone_returns: Vec::new(),
                above: Default::default(),
                patterns: Default::default(),
            };
            rule.check(&file, &mut out);
        }
        rule.finish(&(), &mut out);
        assert!(out.iter().all(|found| found.rule == ID));
        out.iter()
            .map(|found| found.message.split('`').nth(1).unwrap_or_default().to_string())
            .collect()
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What the rule reports in the library `kit` when `beside` lies in the same repository.
fn reported(library: &str, beside: &[(&str, &str)]) -> Vec<String> {
    let mut files = vec![("kit/Cargo.toml", PRIVATE), ("kit/src/lib.rs", library)];
    files.extend(beside);
    Repository::of(&files).reported(&["kit/src/lib.rs"])
}

const LONE: &str = "pub fn lone_helper() {}";
const NONE: [&str; 0] = [];

#[test]
fn reports_public_items_that_nothing_names() {
    let library = "pub fn lone_helper(n: u8) { if n > 0 { lone_helper(n - 1) } }\n\
                   pub struct LoneType { pub at: u8 }\n\
                   pub enum LoneKind { A }\n\
                   pub trait LoneTrait {}\n\
                   pub type LoneAlias = u8;\n\
                   pub const LONE_LIMIT: u8 = 1;\n\
                   pub static LONE_NAME: &str = \"a\";\n\
                   pub mod inner { pub async fn deep_helper() {} }\n\
                   struct Held;\n\
                   impl Held { #[must_use] pub const fn lone_method(&self) -> u8 { 1 } }\n";
    let all = [
        "lone_helper",
        "LoneType",
        "LoneKind",
        "LoneTrait",
        "LoneAlias",
        "LONE_LIMIT",
        "LONE_NAME",
        "deep_helper",
        "lone_method",
    ];
    assert_eq!(reported(library, &[]), all);
}

#[test]
fn a_comment_does_not_use_an_item() {
    let library =
        "/// Not like [`lone_helper`].\n// lone_helper is old\npub fn lone_helper() {\n    // lone_helper\n}\n";
    assert_eq!(reported(library, &[]), ["lone_helper"]);
}

#[test]
fn any_mention_in_the_repository_is_a_use() {
    for (path, text) in [
        ("app/src/main.rs", "fn main() { kit::lone_helper(); }"),
        ("app/src/main.rs", "fn main() { run!(lone_helper); }"),
        ("app/src/main.rs", "#[serde(default = \"kit::lone_helper\")] struct A;"),
        ("app/build.rs", "fn main() { write(\"\\nlone_helper();\"); }"),
        ("kit/tests/all.rs", "#[test] fn t() { kit::lone_helper(); }"),
        (
            "kit/src/other.rs",
            "/// ```\n/// kit::lone_helper();\n/// ```\npub fn used() {}",
        ),
        ("app/templates/page.html", "{{ lone_helper() }}"),
        ("README.md", "Call `lone_helper`."),
    ] {
        assert_eq!(reported(LONE, &[(path, text)]), NONE, "{path}: {text}");
    }
}

#[test]
fn a_name_a_macro_may_build_is_a_use() {
    for text in ["paste! { [<lone_ $what>]() }", "format_ident!(\"{}_helper\", kind)"] {
        let text = format!("fn main() {{ {text} }}");
        assert_eq!(reported(LONE, &[("app/src/main.rs", &text)]), NONE, "{text}");
    }
    let other = "fn main() { paste! { [<get_ $what>]() } }";
    assert_eq!(reported(LONE, &[("app/src/main.rs", other)]), ["lone_helper"]);
}

#[test]
fn items_that_an_attribute_may_use_are_left_alone() {
    for library in [
        "#[no_mangle] pub fn lone_helper() {}",
        "#[tauri::command] pub fn lone_helper() {}",
        "#[allow(dead_code)] pub fn lone_helper() {}",
        "#![allow(dead_code)]\npub fn lone_helper() {}",
        "#[derive(Debug, Action)] pub struct LoneType;",
        "struct Api; #[uniffi::export] impl Api { pub fn lone_helper(&self) {} }",
        "#[pymodule] mod api { pub fn lone_helper() {} }",
        "pub extern \"C\" fn lone_helper() {}",
        "// @generated by a tool\npub fn lone_helper() {}",
        "define! { pub fn lone_helper() {} }",
        "macro_rules! define { () => { pub fn lone_helper() {} } }",
        "#[cfg(test)] pub fn lone_helper() {}",
        "pub(crate) fn lone_helper() {}",
        "pub fn _lone_helper() {}",
    ] {
        assert_eq!(reported(library, &[]), NONE, "{library}");
    }
}

#[test]
fn only_a_library_that_is_not_published_is_checked() {
    let of = |manifest: &str, root: &str, place: &str| {
        let files = [("Cargo.toml", root), ("kit/Cargo.toml", manifest), (place, LONE)];
        Repository::of(&files).reported(&[place])
    };
    let library = "kit/src/lib.rs";
    let shared = "[package]\nname = \"kit\"\npublish.workspace = true\n";
    let members = "[workspace]\nmembers = [\"kit\"]\n[workspace.package]\npublish = ";
    assert_eq!(of(PRIVATE, "", library), ["lone_helper"]);
    assert_eq!(
        of("[package]\nname = \"kit\"\npublish = []\n", "", library),
        ["lone_helper"]
    );
    assert_eq!(of(shared, &format!("{members}false\n"), library), ["lone_helper"]);
    assert_eq!(of(shared, &format!("{members}true\n"), library), NONE);
    assert_eq!(of("[package]\nname = \"kit\"\n", "", library), NONE);
    assert_eq!(
        of("[package]\nname = \"kit\"\npublish = [\"own\"]\n", "", library),
        NONE
    );
    assert_eq!(of(PRIVATE, "", "kit/src/main.rs"), NONE);
}

#[test]
fn a_vendored_copy_is_left_alone() {
    let files = [("vendor/kit/Cargo.toml", PRIVATE), ("vendor/kit/src/lib.rs", LONE)];
    assert_eq!(Repository::of(&files).reported(&["vendor/kit/src/lib.rs"]), NONE);
}

#[test]
fn a_file_no_module_declares_is_left_alone() {
    let files = [
        ("kit/Cargo.toml", PRIVATE),
        ("kit/src/lib.rs", ""),
        ("kit/src/fixture.rs", LONE),
    ];
    assert_eq!(Repository::of(&files).reported(&["kit/src/fixture.rs"]), NONE);
}

#[test]
fn a_missing_submodule_keeps_the_rule_silent() {
    let modules = "[submodule \"app\"]\n\tpath = app\n";
    assert_eq!(reported(LONE, &[(".gitmodules", modules)]), NONE);
    assert_eq!(
        reported(LONE, &[(".gitmodules", modules), ("app/a.txt", "")]),
        ["lone_helper"]
    );
}

#[test]
fn a_constant_of_a_list_is_left_alone() {
    let claims = "pub const A_B: Claim<u8> = 1;\npub const A_C: Claim<bool> = 2;\npub const A_D: Claim<char> = 3;\n";
    assert_eq!(reported(claims, &[]), NONE);
    let two = "pub const LONE_A: u8 = 1;\npub const LONE_B: u8 = 2;\npub const LONE_C: &str = \"\";\n";
    assert_eq!(reported(two, &[]), ["LONE_A", "LONE_B", "LONE_C"]);
    let list = format!("{two}pub const LONE_D: u8 = 3;\n");
    assert_eq!(reported(&list, &[]), ["LONE_C"]);
}

#[test]
fn a_name_built_in_another_way_is_a_use() {
    for (library, code) in [
        ("pub struct ParseError;", "paste! { [<$n Error>] }"),
        ("pub struct LoneWidget;", "paste! { [<Lone $n>] }"),
        ("pub fn load_config() {}", "paste! { [<$n:snake>]() } reg!(LoadConfig);"),
        (
            "pub fn handle_login() {}",
            "quote::format_ident!(\n    \"handle_{}\",\n    x\n)",
        ),
        ("pub fn lone_target() {}", "paste! { [<\n    lone_ $n\n>] }"),
        ("pub fn get_thing() {}", "Ident::new(&format!(\"get_{what}\"), span)"),
        ("pub fn lone_helper() {}", "concat_idents!(lone_, what)"),
    ] {
        let code = format!("fn main() {{ {code} }}");
        assert_eq!(reported(library, &[("app/src/main.rs", &code)]), NONE, "{code}");
    }
    for code in [
        "[<T as Kind>::LONE, 1]",
        "paste! { [<$n Other>] }",
        "format_ident!(\"{}\", lone)",
    ] {
        let code = format!("fn main() {{ {code} }}");
        assert_eq!(reported(LONE, &[("app/src/main.rs", &code)]), ["lone_helper"], "{code}");
    }
}

#[test]
fn another_language_may_write_the_name_in_its_own_style() {
    for (library, path, text) in [
        ("pub fn greet_user() {}", "app/lib.dart", "api.greetUser()"),
        (
            "pub const SPACING_LARGE: u8 = 1;",
            "tokens.json",
            "{\"spacing-large\": 1}",
        ),
    ] {
        assert_eq!(reported(library, &[(path, text)]), NONE, "{text}");
    }
    assert_eq!(
        reported("pub struct Parser;", &[("README.md", "A parser.")]),
        ["Parser"]
    );
    assert_eq!(
        reported(LONE, &[("app/src/main.rs", "struct LoneHelper;")]),
        ["lone_helper"]
    );
}

#[test]
fn dead_code_allowed_around_the_file_is_left_alone() {
    let of = |manifest: &str, library: &str| {
        let manifest = format!("{PRIVATE}{manifest}");
        let root = "[workspace]\nmembers = [\"kit\"]\n[workspace.lints.rust]\nunused = \"allow\"\n";
        let files = [
            ("Cargo.toml", root),
            ("kit/Cargo.toml", &manifest),
            ("kit/src/lib.rs", library),
            ("kit/src/api.rs", LONE),
        ];
        Repository::of(&files).reported(&["kit/src/api.rs"])
    };
    let level = "[lints.rust]\ndead_code = { level = \"allow\", priority = 1 }\n";
    assert_eq!(of("", "pub mod api;"), ["lone_helper"]);
    assert_eq!(
        of(
            "[lints.rust]\ndead_code = \"warn\"\n",
            "#[path = \"api.rs\"] pub mod api;"
        ),
        ["lone_helper"]
    );
    assert_eq!(of("[lints]\nworkspace = true\n", "pub mod api;"), NONE);
    assert_eq!(of(level, "pub mod api;"), NONE);
    assert_eq!(of("", "#![allow(dead_code)]\npub mod api;"), NONE);
    assert_eq!(of("", "#[allow(dead_code)]\npub mod api;"), NONE);
    assert_eq!(of("", "mod a;\n#[pyo3::pymodule]\nmod api;"), NONE);
}

#[test]
fn only_the_lints_of_dead_code_keep_an_item() {
    let inner = |lints: &str| reported(&format!("#![allow({lints})]\n{LONE}"), &[]);
    assert_eq!(inner("\n    dead_code,\n    clippy::all\n"), NONE);
    assert_eq!(inner("unused"), NONE);
    assert_eq!(inner("unused_imports"), ["lone_helper"]);
}

#[test]
fn methods_and_functions_another_crate_calls_by_convention_are_left_alone() {
    let hooked = "#[derive(ext::Hooked)] pub struct Wide;\nimpl Wide { pub fn after_load(&self) {} }";
    assert_eq!(reported(hooked, &[]), NONE);
    assert_eq!(
        reported(
            "pub mod as_text { pub fn serialize() {} pub fn deserialize() {} }",
            &[("a.rs", "as_text")]
        ),
        NONE
    );
}

#[test]
fn any_kind_of_doc_example_is_a_use() {
    for example in [
        "/// ~~~\n/// lone_helper();\n/// ~~~",
        "/// Example:\n///\n///     lone_helper();",
    ] {
        assert_eq!(reported(&format!("{example}\n{LONE}"), &[]), NONE, "{example}");
    }
}

#[test]
fn a_report_of_nitpicker_is_no_use() {
    for (path, text) in [
        (
            "reports/quality/snapshot/report.json",
            "{\"message\": \"`lone_helper` is long\"}",
        ),
        ("out/report.txt", "no-unused-public-item `lone_helper`"),
        (
            "nitpicker.config.json",
            "{\"rule\": \"rust-rules/no-unused-public-item\", \"reason\": \"lone_helper\"}",
        ),
    ] {
        assert_eq!(reported(LONE, &[(path, text)]), ["lone_helper"], "{path}");
    }
}

#[test]
fn a_submodule_is_used_by_the_repository_around_it() {
    let of = |link: &str| {
        let git = ("kit/.git", link);
        let app = ("app/src/main.rs", "fn main() { kit::lone_helper(); }");
        reported(LONE, &[git, app])
    };
    assert_eq!(of("gitdir: ../.git/modules/kit\n"), NONE);
    assert_eq!(of("gitdir: /elsewhere/.git/worktrees/kit\n"), ["lone_helper"]);
}

#[test]
fn a_member_crate_in_a_folder_named_like_build_output_is_read() {
    let root = ("Cargo.toml", "[workspace]\nmembers = [\"kit\", \"dist\"]\n");
    let main = ("dist/src/main.rs", "fn main() { kit::lone_helper(); }");
    assert_eq!(reported(LONE, &[root, main]), ["lone_helper"]);
    assert_eq!(
        reported(LONE, &[root, main, ("dist/Cargo.toml", "[package]\nname = \"dist\"\n")]),
        NONE
    );
}

#[test]
fn a_checkout_inside_a_vendor_folder_is_still_checked() {
    let files = [
        ("vendor/own/.git/HEAD", ""),
        ("vendor/own/Cargo.toml", PRIVATE),
        ("vendor/own/src/lib.rs", LONE),
    ];
    assert_eq!(
        Repository::of(&files).reported(&["vendor/own/src/lib.rs"]),
        ["lone_helper"]
    );
}
