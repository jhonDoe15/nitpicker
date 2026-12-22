use super::{Listed, model};
use crate::context::depth::{Depth, depths};
use crate::context::{FileUnits, Shape, Type, TypeKind, Visibility};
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
            Listed { path, shown: (*shown).to_string() }
        })
        .collect();
    let found = model(&listed);
    let depth = depths(&found.units, &found.incomplete);
    (found.units, depth, found.hand_backs.len())
}

fn package<'d>(rows: &'d [Depth], name: &str) -> &'d Depth {
    rows.iter().find(|row| row.package == name).unwrap_or_else(|| panic!("no {name} in {rows:?}"))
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
    let inner = units.iter().find(|file| file.package == "shop_app::inner").expect("inner");
    assert_eq!(inner.types[0].kind, TypeKind::Module);
    assert_eq!(inner.types[0].members[0].shape, Shape::PassThrough);
    assert!(inner.types[0].members[1].entry);
    assert_eq!(package(&rows, "shop_app").files, 1);
}

#[test]
fn shapes_tell_accessors_factories_and_pass_throughs_apart() {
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
    use Shape::{Accessor, Body, Factory, PassThrough};
    let expected =
        [Accessor, Accessor, Accessor, Accessor, Factory, Factory, PassThrough, Body, Body, Body];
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
