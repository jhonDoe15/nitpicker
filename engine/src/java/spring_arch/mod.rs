//! `spring-arch <out.json> <main-dirs> <unit-test-dirs> [<other-test-dirs>] [--classpath <file>]`: the Spring
//! architecture rules of `engine/parity/spring-arch/archunit` (`ArchRules.java`) on the class files, without a JVM per
//! module. It takes ArchRules' arguments (directory lists joined with the platform's path separator) and writes its
//! `{root, violations}` JSON. The class path file lists one entry (or a separator-joined list) per line.
//!
//! Every ArchRules rule is here: the layout rules (`layout.rs`), the layer rules (`layers.rs`, with the role markers
//! of `--roles`), the jMolecules aggregate rules (`ddd.rs`), the contract rule (`contracts/`), the request rules
//! (`web/`), the bean scope rule (`beans/`), the request-state rule (`state/`) and the test rules (`tests.rs`, on the
//! classes of the test directories). The Gradle and Maven steps run it when the engine is there and write
//! an empty report with a notice when it is off or fails (`languages/java/builds/spring-arch/spring-arch-engine.mts`).
//!
//! Main classes come from `compiled::read`; library lookups (meta-annotations, supertypes) go through the type index
//! over the main and test directories, the class path and the JDK's modules, the way ArchUnit resolves them from its
//! class path (the Gradle step puts the test classes on it).
use std::fmt::Write as _;

mod beans;
mod contracts;
mod ddd;
mod layers;
mod layout;
mod signature;
mod state;
mod tests;
mod web;
mod world;

use super::types::compiled::{self, CompiledClass};
use super::types::index::TypeIndex;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

const SPRING_CONTEXT: &str = "org.springframework.context.ApplicationContext";
pub(crate) const CONFIGURATION: &str = "org.springframework.context.annotation.Configuration";
const ENTITY: &str = "jakarta.persistence.Entity";
const LEGACY_ENTITY: &str = "javax.persistence.Entity";
const KOTLIN_FILE_FACADE: i32 = 2;

/// The classes of the run: the main classes with the facts the rules ask for, and the index for library lookups.
pub(crate) struct Classes {
    pub main: HashMap<String, CompiledClass>,
    index: TypeIndex,
    main_dirs: Vec<PathBuf>,
    library: RefCell<HashMap<String, Option<Box<CompiledClass>>>>,
}

impl Classes {
    pub fn is_annotated_with(&self, class: &str, annotation: &str) -> bool {
        self.main
            .get(class)
            .is_some_and(|class| class.annotations.iter().any(|name| name == annotation))
    }

    pub fn is_assignable_to(&self, class: &str, of: &str) -> bool {
        self.index.is_subtype(class, of)
    }

    /// The outermost class around a class (ArchUnit's enclosing-class chain).
    pub fn owner<'a>(&'a self, class: &'a str) -> &'a str {
        let mut current = class;
        while let Some(outer) = self.main.get(current).and_then(|found| found.outer.as_deref()) {
            current = outer;
        }
        current
    }

    pub fn is_entity(&self, class: &str) -> bool {
        self.annotated(class, ENTITY) || self.annotated(class, LEGACY_ENTITY)
    }

    pub fn is_file_facade(&self, class: &str) -> bool {
        self.main
            .get(class)
            .is_some_and(|found| found.kotlin_kind == Some(KOTLIN_FILE_FACADE))
    }

    pub fn source_file(&self, class: &str) -> &str {
        self.main
            .get(class)
            .and_then(|found| found.source_file.as_deref())
            .unwrap_or("")
    }
}

/// The package of a binary class name; an array type `[Lpkg.Name;` has its component's.
pub(crate) fn package_of(class: &str) -> &str {
    let class = class.trim_start_matches('[');
    let class = class
        .strip_prefix('L')
        .and_then(|rest| rest.strip_suffix(';'))
        .unwrap_or(class);
    class.rsplit_once('.').map_or("", |(package, _)| package)
}

pub(crate) fn is_generated(class: &str) -> bool {
    matches!(class.rsplit('.').next(), Some("package-info" | "module-info"))
}

/// One violation. Equal on rule, class and detail, ordered by them as Java strings (UTF-16 code units).
pub(crate) struct Found {
    pub rule: &'static str,
    pub class_name: String,
    pub file_name: String,
    pub detail: String,
}

impl Found {
    fn key(&self) -> (&str, &str, &str) {
        (self.rule, &self.class_name, &self.detail)
    }

    fn json(&self) -> String {
        format!(
            "{{\"rule\":{},\"className\":{},\"fileName\":{},\"detail\":{}}}",
            quote(self.rule),
            quote(&self.class_name),
            quote(&self.file_name),
            quote(&self.detail)
        )
    }
}

fn utf16_order(left: &str, right: &str) -> std::cmp::Ordering {
    left.encode_utf16().cmp(right.encode_utf16())
}

/// `Found.quote`: backslash before `"` and `\`, `\u00xx` for control characters, the rest as is.
fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' | '\\' => {
                out.push('\\');
                out.push(letter);
            }
            letter if (letter as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", letter as u32);
            }
            letter => out.push(letter),
        }
    }
    out.push('"');
    out
}

/// Adds a violation of a class, attributed to the outermost class around it.
pub(crate) fn add(sink: &mut Vec<Found>, classes: &Classes, rule: &'static str, origin: &str, detail: &str) {
    let owner = classes.owner(origin);
    sink.push(Found {
        rule,
        class_name: owner.to_string(),
        file_name: classes.source_file(owner).to_string(),
        detail: detail.to_string(),
    });
}

/// A directory list joined with the platform's path separator (`:`, `;` on Windows), as ArchRules takes it.
fn directories(joined: &str) -> Vec<PathBuf> {
    std::env::split_paths(joined)
        .filter(|path| !path.as_os_str().is_empty() && path.is_dir())
        .collect()
}

/// The `--classpath` entries: one per line of the file it names (each line may itself be a joined path list), or,
/// when no such file exists, the value split with the platform's path separator.
fn class_path(listed: &str) -> Vec<PathBuf> {
    let text = std::fs::read_to_string(listed).unwrap_or_else(|_| listed.to_string());
    text.lines()
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .flat_map(|entry| std::env::split_paths(entry).collect::<Vec<_>>())
        .collect()
}

pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new("spring-arch", args);
    let (mut positional, mut classpath, mut roles) = (Vec::new(), Vec::new(), None);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--roles" => roles = Some(arguments.value("--roles")),
            "--classpath" => classpath.extend(class_path(&arguments.value("--classpath"))),
            _ => positional.push(arguments.positional(argument)),
        }
    }
    if !(3..=4).contains(&positional.len()) {
        crate::cli::fail(
            "spring-arch: needs <output.json> <main class folders> <unit test class folders> [<other test class folders>]",
        );
    }
    if let Some(missing) = roles.as_deref().filter(|file| !std::path::Path::new(file).is_file()) {
        crate::cli::fail(&format!("spring-arch: cannot read the roles file {missing}"));
    }
    let main_dirs = directories(&positional[1]);
    let unit_dirs = directories(&positional[2]);
    let other_dirs = directories(positional.get(3).map_or("", String::as_str));
    let mut index = TypeIndex::default();
    let entries: Vec<PathBuf> = main_dirs
        .iter()
        .chain(&unit_dirs)
        .chain(&other_dirs)
        .cloned()
        .chain(classpath)
        .collect();
    index.load_binaries(&entries);
    index.load_jdk(&super::types::project::jdk_modules());
    index.settle();
    let classes = Classes {
        main: compiled::read(&main_dirs),
        index,
        main_dirs: main_dirs.clone(),
        library: RefCell::default(),
    };
    let mut found = Vec::new();
    let root = if classes.index.has(SPRING_CONTEXT) {
        layout::root_package(&classes)
    } else {
        None
    };
    if let Some(root) = &root {
        layout::check(&classes, root, &mut found);
    }
    let roles = layers::Roles::load(roles.as_deref());
    if classes.index.has(SPRING_CONTEXT) {
        layers::check(&classes, &roles, &mut found);
        web::check(&classes, &roles, &mut found);
        beans::check(&classes, &mut found);
        state::check(&classes, &mut found);
        tests::check(
            &classes,
            &compiled::read(&unit_dirs),
            &compiled::read(&other_dirs),
            &mut found,
        );
    }
    ddd::check(&classes, &mut found);
    contracts::check(&classes, root.as_deref(), &roles, &mut found);
    found.sort_by(|a, b| {
        utf16_order(a.rule, b.rule)
            .then_with(|| utf16_order(&a.class_name, &b.class_name))
            .then_with(|| utf16_order(&a.detail, &b.detail))
    });
    found.dedup_by(|later, earlier| later.key() == earlier.key());
    let rows: Vec<String> = found.iter().map(Found::json).collect();
    let root = root.map_or("null".to_string(), |root| format!("\"{root}\""));
    let header = crate::engine::report::facts("spring-arch", Vec::new(), serde_json::Value::Null).to_string();
    let json = format!(
        "{},\"root\":{root},\"violations\":[{}]}}\n",
        &header[..header.len() - 1],
        rows.join(",")
    );
    crate::cli::args::write(&positional[0], &json);
}
