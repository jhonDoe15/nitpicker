use super::{Listed, TestModules, model};
use crate::context::depth::{Depth, depths};
use crate::context::{FileUnits, Shape, Type, TypeKind, Visibility};
use crate::rust::crates::listed::{keeping, parsed};
use std::path::PathBuf;

const MANIFEST: &str = "[package]\nname = \"shop-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

const FORWARDING: &str = "
use crate::store::Store;

pub struct OrderService {
    store: Store,
}

impl OrderService {
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    pub fn find(&self, id: u32) -> Order {
        self.store.find(id)
    }

    pub fn save(&self, order: Order) {
        self.store.save(order);
    }

    pub async fn load(&self, id: u32) -> Result<Order, Failure> {
        Ok(self.store.load(id).await?)
    }

    pub fn remove(&self, id: u32) {
        self.store.remove(id)
    }

    pub fn update(&self, id: u32, order: Order) -> bool {
        self.store.update(id, order)
    }

    pub fn count(&self, owner: u32) -> usize {
        crate::store::count(owner)
    }
}

#[cfg(test)]
mod tests {
    pub fn helper(a: u32) -> u32 {
        a
    }
}
";

struct Project(PathBuf);

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn read(label: &str, sources: &[(&str, &str)]) -> (Vec<FileUnits>, Vec<Depth>, usize) {
    let root = std::env::temp_dir().join(format!("nitpicker-model-{label}-{}", std::process::id()));
    let project = Project(root);
    std::fs::create_dir_all(project.0.join("src")).expect("folder");
    std::fs::write(project.0.join("Cargo.toml"), MANIFEST).expect("manifest");
    let listed: Vec<Listed> = sources
        .iter()
        .map(|(shown, text)| {
            let path = project.0.join(shown);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
            std::fs::write(&path, text).expect("source");
            Listed::new(path, (*shown).to_string())
        })
        .collect();
    let found = model(&listed, &TestModules::of(&listed));
    let depth = depths(&found.units, &found.incomplete);
    (found.units, depth, found.hand_backs.len())
}

fn package<'d>(rows: &'d [Depth], name: &str) -> &'d Depth {
    rows.iter()
        .find(|row| row.package == name)
        .unwrap_or_else(|| panic!("no {name} in {rows:?}"))
}

fn unit<'u>(units: &'u [FileUnits], name: &str) -> &'u Type {
    let found = units.iter().flat_map(|file| &file.types).find(|unit| unit.name == name);
    found.unwrap_or_else(|| panic!("no {name}"))
}

#[test]
fn a_module_that_only_forwards_is_shallow() {
    let lib = "mod service;\nmod store;\n";
    let (_, rows, lost) = read("forward", &[("src/lib.rs", lib), ("src/service.rs", FORWARDING)]);
    let row = package(&rows, "shop_app::service");
    assert_eq!(lost, 0);
    assert_eq!((row.interface_members, row.pass_throughs, row.bodies), (6, 6, 6));
    assert!(row.shallow, "{row:?}");
    assert!(rows.iter().all(|row| !row.package.ends_with("tests")));
}

#[test]
fn work_behind_the_interface_makes_a_module_deep() {
    let deep = "
pub fn total(values: &[u32], scale: u32) -> u32 {
    let mut sum = 0;
    for value in values {
        match value.checked_mul(scale) {
            Some(found) => sum += found,
            None => return u32::MAX,
        }
    }
    let doubled = sum * 2;
    let halved = doubled / 2;
    halved
}
";
    let (_, rows, _) = read("deep", &[("src/lib.rs", "mod math;\n"), ("src/math.rs", deep)]);
    let row = package(&rows, "shop_app::math");
    assert!(row.implementation >= 7, "{row:?}");
    assert!(!row.shallow);
}

#[test]
fn types_traits_and_impls_take_their_members_and_visibility() {
    let text = "
pub trait Source {
    fn read(&self) -> u32;
    fn twice(&self) -> u32 { self.read() * 2 }
}
pub(crate) struct Fixed { pub value: u32 }
impl Source for Fixed {
    fn read(&self) -> u32 { self.value }
}
pub struct Plain { pub a: u32 }
pub struct Failed { pub why: String }
impl std::error::Error for Failed {}
struct Secret;
impl Secret {
    pub fn open(&self) {}
}
pub const LIMIT: u32 = 3;
pub mod inner {
    pub fn id(a: u32) -> u32 { super::keep(a) }
    #[no_mangle]
    pub extern \"C\" fn exported() {}
}
";
    let (units, rows, _) = read("types", &[("src/lib.rs", text)]);
    let source = unit(&units, "Source");
    assert_eq!(source.kind, TypeKind::Interface);
    assert!(source.members[0].is_abstract && !source.members[1].is_abstract);
    let fixed = unit(&units, "Fixed");
    assert_eq!(fixed.supertypes, ["Source"]);
    assert_eq!(fixed.visibility, Visibility::Module);
    let read = fixed.members.iter().find(|member| member.name == "read").expect("read");
    assert!(read.overrides && read.visibility == Visibility::Module && read.shape == Shape::Accessor);
    assert!(unit(&units, "Plain").data && unit(&units, "Failed").data && !fixed.data);
    assert_eq!(unit(&units, "Secret").members[0].visibility, Visibility::Hidden);
    let inner = units
        .iter()
        .find(|file| file.package == "shop_app::inner")
        .expect("inner");
    assert_eq!(inner.types[0].kind, TypeKind::Module);
    assert_eq!(inner.types[0].members[0].shape, Shape::PassThrough);
    assert!(inner.types[0].members[1].entry);
    assert_eq!(package(&rows, "shop_app").files, 1);
}

#[test]
fn shapes_tell_accessors_factories_and_pass_throughs_apart() {
    use Shape::{Accessor, Body, Factory};
    let text = "
pub struct Held { name: String, items: Vec<u32> }
impl Held {
    pub fn name(&self) -> &str { &self.name }
    pub fn copy(&self) -> String { self.name.clone() }
    pub fn rename(&mut self, name: String) { self.name = name; }
    pub fn named(mut self, name: String) -> Self { self.name = name; self }
    pub fn empty() -> Self { Self { name: String::new(), items: Vec::new() } }
    pub fn make() -> Vec<u32> { Vec::new() }
    pub fn push(&mut self, item: u32) { self.items.push(item) }
    pub fn swapped(&self, a: u32, b: u32) -> u32 { self.mix(b, a) }
    pub fn mix(&self, a: u32, b: u32) -> u32 { a.pow(b) }
    pub fn pair(&self, (a, b): (u32, u32)) -> u32 { join(a, b) }
}
";
    let (units, _, _) = read("shapes", &[("src/lib.rs", text)]);
    let shapes: Vec<Shape> = unit(&units, "Held")
        .members
        .iter()
        .filter(|member| member.kind == crate::context::MemberKind::Method)
        .map(|member| member.shape)
        .collect();
    let expected = [
        Accessor, Accessor, Accessor, Accessor, Factory, Factory, Accessor, Body, Body, Body,
    ];
    assert_eq!(shapes, expected);
}

#[test]
fn a_broken_file_is_handed_back_and_its_module_left_out() {
    let lib = "mod service;\nmod store;\n";
    let sources = [("src/lib.rs", lib), ("src/service.rs", "pub fn broken( {")];
    let (_, rows, lost) = read("broken", &sources);
    assert_eq!(lost, 1);
    assert!(rows.iter().all(|row| row.package != "shop_app::service"));
}

#[test]
fn a_trait_counts_for_its_one_implementer_and_not_for_a_family() {
    let text = "
pub struct One;
impl crate::port::Store for One {
    fn get(&self) {}
}
pub struct Left;
impl crate::port::Sink for Left {
    fn put(&self) {}
}
pub struct Right;
impl crate::port::Sink for Right {
    fn put(&self) {}
}
";
    let (units, _, _) = read("family", &[("src/lib.rs", text)]);
    assert_eq!(unit(&units, "One").supertypes, ["Store"]);
    assert!(unit(&units, "Left").supertypes.is_empty() && unit(&units, "Right").supertypes.is_empty());
}

fn forwards(owner: &str) -> String {
    let method = |at| format!("pub fn m{at}(&self, x: u32) -> u32 {{ self.inner.m{at}(x) }}\n");
    let methods: String = (0..6).map(method).collect();
    format!("impl {owner} {{\n{methods}}}\n")
}

#[test]
fn an_impl_in_another_file_takes_the_visibility_of_its_type() {
    let lib = "mod held;\nmod other;\nstruct Secret;\n";
    let held = format!("{}pub struct Gateway {{ inner: Remote }}\n", forwards("Gateway"));
    let other = "
struct Gateway;
impl std::error::Error for Gateway {}
impl crate::Secret { pub fn open(&self) {} }
";
    let sources = [
        ("src/lib.rs", lib),
        ("src/held.rs", held.as_str()),
        ("src/other.rs", other),
    ];
    let (units, rows, _) = read("apart", &sources);
    assert!(package(&rows, "shop_app::held").shallow, "{rows:?}");
    assert_eq!(unit(&units, "Secret").visibility, Visibility::Hidden);
}

#[test]
fn a_newtype_over_a_collection_is_not_a_layer() {
    let text = "
use std::collections::BTreeMap;
type Inner = BTreeMap<u32, u32>;
pub struct Map { inner: Inner }
impl Map {
    pub fn get(&self, key: &u32) -> Option<&u32> { self.inner.get(key) }
    pub fn len(&self) -> usize { self.inner.len() }
}
pub struct Stack(Vec<u32>);
impl Stack {
    pub fn push(&mut self, item: u32) { self.0.push(item) }
}
";
    let (units, _, _) = read("newtype", &[("src/lib.rs", text)]);
    for name in ["Map", "Stack"] {
        let members = unit(&units, name).members.iter();
        let methods = members.filter(|member| member.kind == crate::context::MemberKind::Method);
        assert!(
            methods.map(|member| member.shape).all(|shape| shape == Shape::Accessor),
            "{name}"
        );
    }
}

#[test]
fn entry_blocks_platform_variants_and_test_fields_are_not_counted_twice() {
    let text = "
pub struct Api { c: Remote, #[cfg(test)] pub probe: u32 }
#[wasm_bindgen]
impl Api { pub fn a(&self, x: u32) -> u32 { self.c.a(x) } }
#[cfg(unix)]
pub mod imp { pub fn open(a: u32, b: u32) -> u32 { join(a, b) } }
#[cfg(windows)]
pub mod imp { pub fn open(a: u32, b: u32) -> u32 { join(a, b) } }
pub fn bytes() -> Vec<u8> { Vec::<u8>::new() }
";
    let (units, rows, _) = read("variants", &[("src/lib.rs", text)]);
    let api = unit(&units, "Api");
    assert!(api.members.iter().any(|member| member.entry));
    assert!(api.members.iter().all(|member| member.name != "probe"));
    let imp = package(&rows, "shop_app::imp");
    assert_eq!((imp.files, imp.interface_members, imp.interface), (1, 1, 3));
    let free = units.iter().flat_map(|file| &file.types).flat_map(|unit| &unit.members);
    assert!(
        free.filter(|member| member.name == "bytes")
            .all(|member| member.shape == Shape::Factory)
    );
}

#[test]
fn every_binary_is_its_own_module() {
    let main = "pub fn run(a: u32) -> u32 { a }\n";
    let (_, rows, _) = read(
        "bins",
        &[
            ("src/lib.rs", ""),
            ("src/bin/a/main.rs", main),
            ("src/bin/b/main.rs", main),
        ],
    );
    let names: Vec<&str> = rows.iter().map(|row| row.package.as_str()).collect();
    assert_eq!(names, ["shop_app[src/bin/a/main]", "shop_app[src/bin/b/main]"]);
}

#[test]
fn a_file_the_run_holds_is_parsed_once_for_everyone_who_reads_it() {
    let project = Project(std::env::temp_dir().join(format!("nitpicker-held-{}", std::process::id())));
    std::fs::create_dir_all(&project.0).expect("folder");
    let path = crate::rust::crates::normal(&project.0.join("lib.rs"));
    std::fs::write(&path, "pub fn first() {}").expect("source");
    let text = || parsed(&path, |file| file.text.clone());
    let listed = Listed::new(path.clone(), "lib.rs".to_string());
    let held = listed.file().map(std::ptr::from_ref);
    assert_eq!(parsed(&path, std::ptr::from_ref), held);
    std::fs::write(&path, "pub fn second() {}").expect("source");
    assert_eq!(text().as_deref(), Some("pub fn first() {}"));
    drop(listed);
    assert_eq!(text().as_deref(), Some("pub fn second() {}"));
}

#[test]
fn a_kept_file_is_parsed_once_across_runs() {
    let project = Project(std::env::temp_dir().join(format!("nitpicker-kept-{}", std::process::id())));
    std::fs::create_dir_all(&project.0).expect("folder");
    let path = crate::rust::crates::normal(&project.0.join("lib.rs"));
    std::fs::write(&path, "pub fn first() {}").expect("source");
    let keeping = keeping();
    assert!(parsed(&path, |file| file.text.len()).is_some());
    std::fs::write(&path, "pub fn second() {}").expect("source");
    let text = || {
        Listed::new(path.clone(), "lib.rs".to_string())
            .file()
            .map(|file| file.text.clone())
    };
    assert_eq!(text().as_deref(), Some("pub fn first() {}"));
    drop(keeping);
    assert_eq!(text().as_deref(), Some("pub fn second() {}"));
}

#[test]
fn the_module_tree_is_read_from_the_files_the_run_holds() {
    let project = Project(std::env::temp_dir().join(format!("nitpicker-held-tree-{}", std::process::id())));
    std::fs::create_dir_all(project.0.join("src/a")).expect("folder");
    std::fs::write(project.0.join("Cargo.toml"), MANIFEST).expect("manifest");
    let listed = [("src/lib.rs", "mod a;"), ("src/a.rs", "mod b;"), ("src/a/b.rs", "")].map(|(name, text)| {
        let path = project.0.join(name);
        std::fs::write(&path, text).expect("source");
        Listed::new(path, name.to_string())
    });
    let files = listed.each_ref().map(|listed| listed.file().expect("a parsed file"));
    std::fs::write(project.0.join("src/a.rs"), "").expect("source");
    let (_, module) = crate::rust::crates::Model::of(files[2]).place().expect("a place");
    assert_eq!(module, ["a", "b"]);
}

/// The module path of each asked file of a package with these files; `-` for a file outside its tree.
fn places(folder: &str, files: &[(String, String)], asked: &[&str]) -> Vec<String> {
    let project = Project(std::env::temp_dir().join(format!("nitpicker-{folder}-{}", std::process::id())));
    let written = files.iter().map(|(name, text)| (name.as_str(), text.as_str()));
    for (name, text) in written.chain([("Cargo.toml", MANIFEST)]) {
        let path = project.0.join(name);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
        std::fs::write(path, text).expect("source");
    }
    let place = |name: &&str| {
        let file = crate::engine::runner::parse(&project.0.join(name), &crate::rust::Rust).expect("a file");
        let place = crate::rust::crates::Model::of(&file).place();
        place.map_or_else(|| "-".to_string(), |(_, module)| module.join("::"))
    };
    asked.iter().map(place).collect()
}

/// A file with a module declaration for each (name, file).
fn declaring(name: &str, modules: &[(&str, &str)]) -> (String, String) {
    let declared = |(module, file): &(&str, &str)| format!("#[path = \"{file}\"]\nmod {module};\n");
    (name.to_string(), modules.iter().map(declared).collect())
}

#[test]
fn files_outside_a_tree_that_loops_or_behind_a_path_are_placed_in_time() {
    let files = [
        declaring(
            "src/lib.rs",
            &[("again", "again.rs"), ("near", "far.rs"), ("later", "far.rs")],
        ),
        declaring("src/again.rs", &[("x", "again.rs"), ("y", "again.rs")]),
        declaring("src/far.rs", &[]),
        declaring("src/outside.rs", &[]),
    ];
    let asked = ["src/outside.rs", "src/far.rs", "src/again.rs"];
    assert_eq!(places("loop", &files, &asked), ["-", "later", "again"]);
}

#[test]
fn a_file_declared_from_two_folders_leads_to_the_modules_of_both() {
    let files = [
        (
            "src/lib.rs".to_string(),
            "#[path = \"foo.rs\"]\nmod also;\nmod foo;\n".to_string(),
        ),
        ("src/foo.rs".to_string(), "mod k;\n".to_string()),
        declaring("src/k.rs", &[("q", "first.rs")]),
        declaring("src/foo/k.rs", &[("q", "second.rs")]),
        declaring("src/first.rs", &[]),
        declaring("src/foo/second.rs", &[]),
    ];
    let asked = ["src/first.rs", "src/foo/second.rs"];
    assert_eq!(places("two-folders", &files, &asked), ["also::k::q", "foo::k::q"]);
}

#[test]
fn a_file_first_met_at_the_depth_limit_is_followed_again_from_nearer_to_the_root() {
    let link = |at: usize| {
        if at < 29 {
            format!("a{at}.rs")
        } else {
            "t0.rs".to_string()
        }
    };
    let mut files = vec![declaring("src/lib.rs", &[("a", "a0.rs"), ("z", "t0.rs")])];
    files.extend((0..29).map(|at| declaring(&format!("src/a{at}.rs"), &[("a", &link(at + 1))])));
    files.extend((0..3).map(|at| declaring(&format!("src/t{at}.rs"), &[("t", &format!("t{}.rs", at + 1))])));
    files.push(declaring("src/t3.rs", &[]));
    assert_eq!(places("depth", &files, &["src/t3.rs"]), ["z::t::t::t"]);
}
