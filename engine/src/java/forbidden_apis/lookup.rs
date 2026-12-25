//! Where the check finds the class a name stands for, as forbiddenapis' class loader does: the JDK first (its
//! parent loader), then the class path entries in the order given, then the folders being checked.
use crate::java::bytecode::class::{ClassFile, Options};
use crate::java::effects::classes::store::{Entry, Jar, Store};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const POLYMORPHIC_DESC: &str = "([Ljava/lang/Object;)Ljava/lang/Object;";
const POLYMORPHIC_PACKAGE: &str = "java/lang/invoke/";
const ACC_VARARGS: u32 = 0x0080;
const ACC_NATIVE: u32 = 0x0100;
const ACC_INTERFACE: u32 = 0x0200;
const PORTABLE_PACKAGES: [&str; 6] = [
    "java/",
    "javax/",
    "org/ietf/jgss/",
    "org/omg/",
    "org/w3c/dom/",
    "org/xml/sax/",
];
const HEADER: Options = Options {
    skip_code: true,
    skip_debug: true,
    skip_frames: true,
};

/// `ClassMetadata`: what the check asks of a class it does not scan.
pub struct Meta {
    pub name: Arc<str>,
    pub super_name: Option<Arc<str>>,
    pub interfaces: Vec<Arc<str>>,
    pub interface: bool,
    pub runtime: bool,
    methods: HashMap<Arc<str>, Vec<Arc<str>>>,
    fields: HashSet<Arc<str>>,
    polymorphic: HashSet<Arc<str>>,
}

impl Meta {
    pub fn of(class: &ClassFile, runtime: bool) -> Meta {
        let mut methods: HashMap<Arc<str>, Vec<Arc<str>>> = HashMap::new();
        let mut polymorphic = HashSet::new();
        let package = class.name.starts_with(POLYMORPHIC_PACKAGE);
        for method in &class.methods {
            methods
                .entry(method.name.clone())
                .or_default()
                .push(method.desc.clone());
            let wild = method.access & ACC_VARARGS != 0 && method.access & ACC_NATIVE != 0;
            if package && wild && &*method.desc == POLYMORPHIC_DESC {
                polymorphic.insert(method.name.clone());
            }
        }
        Meta {
            name: class.name.clone(),
            super_name: class.super_name.clone(),
            interfaces: class.interfaces.clone(),
            interface: class.access & ACC_INTERFACE != 0,
            runtime,
            methods,
            fields: class.fields.iter().map(|field| field.name.clone()).collect(),
            polymorphic,
        }
    }

    pub fn has_method(&self, name: &str, desc: &str) -> bool {
        self.methods
            .get(name)
            .is_some_and(|descs| descs.iter().any(|known| &**known == desc))
    }

    pub fn methods_named<'a>(&'a self, name: &str) -> impl Iterator<Item = &'a Arc<str>> {
        self.methods.get(name).into_iter().flatten()
    }

    pub fn has_field(&self, name: &str) -> bool {
        self.fields.contains(name)
    }

    pub fn is_polymorphic(&self, name: &str) -> bool {
        self.polymorphic.contains(name)
    }

    pub fn non_portable(&self) -> bool {
        self.runtime && !PORTABLE_PACKAGES.iter().any(|prefix| self.name.starts_with(prefix))
    }
}

enum Source {
    Folder(PathBuf),
    Archive(Arc<Jar>),
}

pub struct Classes {
    store: Arc<Store>,
    path: Vec<Source>,
    known: Mutex<HashMap<String, Option<Arc<Meta>>>>,
}

impl Classes {
    pub fn new(entries: &[String]) -> Classes {
        let store = Arc::new(Store::default());
        let source = |entry: &String| match store.entry(entry) {
            Entry::Folder(folder) => Some(Source::Folder(folder)),
            Entry::Archive(jar) => Some(Source::Archive(jar)),
            Entry::Neither => Path::new(entry)
                .is_file()
                .then(|| store.jar(Path::new(entry)))
                .flatten()
                .map(Source::Archive),
        };
        let path = entries.iter().filter_map(source).collect();
        Classes {
            store,
            path,
            known: Mutex::default(),
        }
    }

    fn read(&self, name: &str) -> Option<Meta> {
        if let Some((origin, bytes)) = self.store.jdk_class(name) {
            return Some(Meta::of(&*self.store.header(&origin, &bytes)?, true));
        }
        let resource = format!("{name}.class");
        for source in &self.path {
            let bytes = match source {
                Source::Folder(folder) => std::fs::read(folder.join(&resource)).ok(),
                Source::Archive(jar) => jar.read(&resource),
            };
            if let Some(class) = bytes.and_then(|bytes| ClassFile::read(&bytes, HEADER).ok()) {
                return Some(Meta::of(&class, false));
            }
        }
        None
    }

    pub fn meta(&self, name: &str) -> Option<Arc<Meta>> {
        if let Some(known) = self
            .known
            .lock()
            .expect("no thread panics while it holds the map")
            .get(name)
        {
            return known.clone();
        }
        let meta = self.read(name).map(Arc::new);
        self.known
            .lock()
            .expect("no thread panics while it holds the map")
            .insert(name.to_string(), meta.clone());
        meta
    }
}
