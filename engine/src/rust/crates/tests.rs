use super::resolve::segments;
use super::{Model, manifest, scope};
use crate::engine::source::{ParentTable, SourceFile, walk};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tree_sitter::Node;

fn fixture(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rust/crates/workspace")
        .join(relative)
}

fn parse(path: &Path) -> SourceFile {
    crate::engine::runner::parse(&path.to_path_buf(), &crate::rust::Rust).expect("parse")
}

fn source(path: &Path, text: &str) -> SourceFile {
    let tree = crate::engine::runner::parse_text(text, &crate::rust::Rust).expect("tree");
    SourceFile {
        path: path.to_string_lossy().into_owned(),
        text: text.to_string(),
        tree,
        names: Default::default(),
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    }
}

/// The smallest named node that spans `written`, found at its first place inside the first `context`.
fn node<'t>(file: &'t SourceFile, context: &str, written: &str) -> Node<'t> {
    let start = file.text.find(context).expect("context") + context.find(written).expect("written");
    file.tree
        .root_node()
        .named_descendant_for_byte_range(start, start + written.len())
        .expect("node")
}

/// What the model of a fixture file resolves each written path to, at its first place inside its context.
fn resolved(relative: &str, cases: &[(&str, &str)]) -> Vec<Option<String>> {
    let file = parse(&fixture(relative));
    let model = Model::of(&file);
    cases
        .iter()
        .map(|(context, written)| model.resolve(node(&file, context, written)))
        .collect()
}

#[test]
fn members_inherit_the_workspace_edition_and_dependencies_with_locked_versions() {
    let app = manifest::at(&fixture("crates/app")).expect("app");
    assert_eq!(
        (app.name.as_str(), app.edition.as_str(), app.library),
        ("app", "2021", false)
    );
    assert_eq!(app.workspace.as_deref(), Some(super::normal(&fixture("")).as_path()));
    let tokio = &app.dependencies["tokio"];
    assert_eq!(
        (tokio.package.as_str(), tokio.version.as_deref(), tokio.features.clone()),
        ("tokio", Some("1.40.0"), vec!["sync".to_string(), "rt".to_string()])
    );
    let futures = &app.dependencies["futures03"];
    assert_eq!(
        (
            futures.package.as_str(),
            futures.version.as_deref(),
            futures.path.is_none()
        ),
        ("futures", Some("0.3.31"), true)
    );
    assert_eq!(app.dependencies["rand"].version.as_deref(), Some("0.8.5"));
    assert_eq!(
        app.dependencies["core_lib"].path.as_deref(),
        Some(super::normal(&fixture("crates/core-lib")).as_path())
    );
    let core = manifest::at(&fixture("crates/core-lib")).expect("core-lib");
    assert_eq!(
        (core.edition.as_str(), core.library, core.crate_name()),
        ("2021", true, "core_lib".to_string())
    );
    let old = manifest::at(&fixture("crates/old")).expect("old");
    assert_eq!(
        (old.edition.as_str(), old.dependencies["serde"].version.as_deref()),
        ("2015", Some("1"))
    );
    let skipped = manifest::at(&fixture("crates/skipped/src")).expect("skipped");
    assert_eq!((skipped.edition.as_str(), skipped.workspace.is_none()), ("2018", true));
}

#[test]
fn each_package_is_read_once_and_shared_by_its_files() {
    let package = manifest::at(&fixture("crates/app")).expect("app");
    let main = manifest::of(&fixture("crates/app/src/main.rs")).expect("main");
    let odd = manifest::of(&fixture("crates/app/src/elsewhere/odd.rs")).expect("odd");
    assert!(Arc::ptr_eq(&package, &main) && Arc::ptr_eq(&main, &odd));
    assert!(manifest::at(&fixture("")).is_none());
    let file = parse(&fixture("crates/app/src/main.rs"));
    let model = Model::of(&file);
    assert_eq!(
        model.dependency("core-lib").map(|found| found.package.as_str()),
        Some("core-lib")
    );
    assert_eq!(
        model.dependency("futures").and_then(|found| found.version.as_deref()),
        Some("0.3.31")
    );
    assert!(model.dependency("serde").is_none());
}

#[test]
fn aliased_renamed_prelude_and_reexported_names_resolve_to_their_canonical_paths() {
    let cases = [
        ("AsyncMutex::new(0)", "AsyncMutex::new"),
        ("futures03::future::ready(lock)", "futures03::future::ready(lock)"),
        ("impl Stream", "Stream"),
        ("impl Write", "Write"),
        ("core_lib::sync::Shared::new", "core_lib::sync::Shared::new"),
        ("core_lib::reexported::nap", "core_lib::reexported::nap"),
        ("std::thread::sleep", "std::thread::sleep"),
        ("Vec::new()", "Vec::new"),
        ("odd::Thing::make", "odd::Thing::make"),
        ("jobs::run()", "jobs::run"),
        ("    sleep();", "sleep()"),
    ];
    let expected = [
        Some("tokio::sync::Mutex::new"),
        Some("futures::future::ready"),
        Some("futures::stream::Stream"),
        Some("std::io::Write"),
        Some("tokio::sync::Mutex::new"),
        Some("std::thread::sleep"),
        Some("std::thread::sleep"),
        Some("std::vec::Vec::new"),
        Some("app::odd::Thing::make"),
        Some("app::jobs::run"),
        None,
    ];
    assert_eq!(
        resolved("crates/app/src/main.rs", &cases),
        expected.map(|path| path.map(str::to_string))
    );
}

#[test]
fn module_paths_follow_globs_of_parents_and_stop_at_unknown_globs() {
    let cases = [
        ("AsyncMutex::new", "AsyncMutex::new"),
        ("crate::odd::Thing", "crate::odd::Thing"),
        ("Unknown::new", "Unknown::new"),
        ("super::run", "super::run"),
    ];
    let expected = [
        Some("tokio::sync::Mutex::new"),
        Some("app::odd::Thing"),
        None,
        Some("app::jobs::run"),
    ];
    assert_eq!(
        resolved("crates/app/src/jobs.rs", &cases),
        expected.map(|path| path.map(str::to_string))
    );
    assert_eq!(
        resolved("crates/app/src/elsewhere/odd.rs", &[("self::Thing", "self::Thing")]),
        [Some("app::odd::Thing".to_string())]
    );
}

#[test]
fn a_2015_use_path_starts_at_the_crate_root_and_follows_extern_crate_aliases() {
    assert_eq!(
        resolved("crates/old/src/model.rs", &[("T: Serialize", "Serialize")]),
        [Some("serde::Serialize".to_string())]
    );
}

#[test]
fn without_a_manifest_use_paths_name_crates_and_other_paths_stay_unknown() {
    let path = std::env::temp_dir().join("nitpicker-crate-model-none").join("a.rs");
    let text = "use tokio::sync::Mutex as M;\nfn f<T: Default>(x: u8) { M::new(); Vec::new(); x::y(); <T as Default>::default(); Self::new(); x.clone(); ::rand::random(); x; }\n";
    let file = source(&path, text);
    let model = Model::of(&file);
    assert!(model.dependency("tokio").is_none());
    let cases = [
        "M::new",
        "Vec::new",
        "x::y",
        "<T as Default>::default",
        "Self::new",
        "x.clone()",
        "::rand::random",
        "x; }",
    ];
    let found: Vec<Option<String>> = cases
        .iter()
        .map(|written| model.resolve(node(&file, written, written.trim_end_matches("; }"))))
        .collect();
    let expected = [
        Some("tokio::sync::Mutex::new"),
        Some("std::vec::Vec::new"),
        None,
        None,
        None,
        None,
        Some("rand::random"),
        None,
    ];
    assert_eq!(found, expected.map(|path| path.map(str::to_string)));
}

#[test]
fn use_trees_bind_groups_aliases_self_and_globs_and_skip_underscores() {
    let text = "use a::{b as c, d::*, self, e::{f, g as _}};\npub(crate) use ::h::i;\nuse r#type::x;\nextern crate k as l;\nuse j /* note */ ::m; // done\nstruct S;\nmod n {}\nfn o() {}\n";
    let file = source(Path::new("a.rs"), text);
    let read = scope::of(&file, file.tree.root_node());
    let mut imports: Vec<(String, String)> = read
        .imports
        .iter()
        .map(|(name, path)| (name.clone(), path.join("|")))
        .collect();
    imports.sort();
    let expected = [
        ("a", "a"),
        ("c", "a|b"),
        ("f", "a|e|f"),
        ("i", "::|h|i"),
        ("l", "::|k"),
        ("m", "j|m"),
        ("x", "type|x"),
    ];
    assert_eq!(
        imports,
        expected.map(|(name, path)| (name.to_string(), path.to_string()))
    );
    assert_eq!(read.globs, [vec!["a".to_string(), "d".to_string()]]);
    let mut items: Vec<&String> = read.items.iter().collect();
    items.sort();
    assert_eq!(items, ["S", "n", "o"]);
}

#[test]
fn written_paths_drop_generic_arguments_and_reject_what_is_not_a_path() {
    let plain = |written: &[&str]| Some(written.iter().map(|part| part.to_string()).collect::<Vec<_>>());
    assert_eq!(segments("HashMap::<K, V>::new"), plain(&["HashMap", "new"]));
    assert_eq!(segments("Vec < u8 >"), plain(&["Vec"]));
    assert_eq!(segments("::std::r#mod::x"), plain(&["::", "std", "mod", "x"]));
    for rejected in ["<T as Trait>::f", "a.b", "Fn(u8) -> u8", "Vec<u8", ""] {
        assert_eq!(segments(rejected), None, "{rejected}");
    }
    assert_eq!(scope::prelude("TryFrom", 2018), None);
    assert_eq!(
        (scope::prelude("TryFrom", 2021), scope::prelude("Future", 2024)),
        (Some("std::convert::TryFrom"), Some("std::future::Future"))
    );
}

#[test]
fn the_engine_source_resolves_through_one_cached_package() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let files = crate::engine::runner::collect_files(&[root.join("src")], &crate::rust::Rust);
    let started = std::time::Instant::now();
    let (mut paths, mut placed) = (0usize, 0usize);
    for path in &files {
        let file = parse(path);
        let parents = ParentTable::of(file.tree.root_node());
        let model = Model::of(&file);
        walk(file.tree.root_node(), |inner| {
            if inner.kind() == "scoped_identifier" {
                paths += 1;
                placed += usize::from(model.resolve(inner).is_some());
            }
        });
        drop(parents);
    }
    eprintln!(
        "crate model over the engine: {} files, {placed} of {paths} paths placed in {:?}",
        files.len(),
        started.elapsed()
    );
    assert!(placed > files.len());
    let package = manifest::at(root).expect("engine");
    assert!(Arc::ptr_eq(
        &package,
        &manifest::of(&root.join("src/rust/mod.rs")).expect("package")
    ));
    let module = parse(&root.join("src/rust/mod.rs"));
    let call = node(
        &module,
        "crate::custom::rust::run(file, out)",
        "crate::custom::rust::run(file, out)",
    );
    assert_eq!(
        Model::of(&module).resolve(call).as_deref(),
        Some("nitpicker_engine::custom::rust::run")
    );
}

#[test]
fn modules_that_all_glob_import_each_other_are_searched_once() {
    const MODULES: usize = 14;
    let folder = std::env::temp_dir().join(format!("nitpicker-glob-web-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("src")).expect("folder");
    std::fs::write(
        folder.join("Cargo.toml"),
        "[package]\nname = \"web\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .expect("manifest");
    let globs: String = (0..MODULES)
        .map(|other| format!("pub use crate::m{other}::*;\n"))
        .collect();
    let declared: String = (0..MODULES).map(|each| format!("mod m{each};\n")).collect();
    std::fs::write(
        folder.join("src/lib.rs"),
        format!("{declared}use m0::*;\nfn f() {{ Found; missing(); }}\n"),
    )
    .expect("lib");
    for each in 0..MODULES {
        let own = if each + 1 == MODULES { "pub struct Found;\n" } else { "" };
        std::fs::write(folder.join(format!("src/m{each}.rs")), format!("{globs}{own}")).expect("module");
    }
    let file = parse(&folder.join("src/lib.rs"));
    let model = Model::of(&file);
    let started = std::time::Instant::now();
    let found = model.resolve(node(&file, "Found;", "Found"));
    let missing = model.resolve(node(&file, "missing()", "missing"));
    let took = started.elapsed();
    std::fs::remove_dir_all(&folder).expect("removed");
    assert_eq!((found, missing), (Some(format!("web::m{}::Found", MODULES - 1)), None));
    assert!(
        took.as_secs() < 20,
        "searching {MODULES} modules that import each other took {took:?}"
    );
}

#[test]
fn a_long_list_is_walked_without_reading_its_siblings_for_each_entry() {
    let entries = "    1,\n".repeat(10_000);
    let items = "pub fn g() {}\n".repeat(10_000);
    let file = source(
        Path::new("/nowhere/lib.rs"),
        &format!("pub const TABLE: &[u32] = &[\n{entries}];\n{items}"),
    );
    let started = std::time::Instant::now();
    assert!(Model::of(&file).imports().is_empty());
    assert!(started.elapsed().as_secs() < 20, "took {:?}", started.elapsed());
}
