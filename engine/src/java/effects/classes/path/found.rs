//! Where the class file of a name is, before its bytes are read.
use crate::java::effects::classes::store::Jar;
use crate::java::types::jimage::Opened;
use std::path::PathBuf;
use std::sync::Arc;

pub enum Found {
    File(PathBuf),
    /// An entry of a class path jar, by its resource name.
    Packed(Arc<Jar>, String),
    /// A class of a `jmod` of the JDK, by its internal name.
    Module(Arc<Jar>, String),
    /// An entry of the JDK's `lib/modules`, by its position.
    Image(Arc<Opened>, usize),
}

impl Found {
    /// A name for the file the class is read from.
    pub fn origin(&self) -> String {
        match self {
            Found::File(file) => file.to_string_lossy().into_owned(),
            Found::Packed(jar, resource) => format!("{}!{resource}", jar.path.display()),
            Found::Module(_, name) => format!("jdk!{name}"),
            Found::Image(opened, at) => format!("jdk!{}", opened.entries[*at].name),
        }
    }

    pub fn bytes(&self) -> Option<Vec<u8>> {
        match self {
            Found::File(file) => std::fs::read(file).ok(),
            Found::Packed(jar, resource) => jar.read(resource),
            Found::Module(jar, name) => jar.read(&format!("classes/{name}.class")),
            Found::Image(opened, at) => {
                let entry = &opened.entries[*at];
                opened.image.read(entry.offset, entry.size)
            }
        }
    }
}
