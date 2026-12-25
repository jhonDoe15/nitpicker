use std::path::Path;

pub const MINIMUM_VALUES: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Family {
    Script,
    Java,
    Rust,
}

#[derive(Clone, Debug)]
pub struct Format {
    pub pattern: String,
    pub flags: String,
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Debug)]
pub struct Listed {
    pub name: String,
    pub values: Vec<String>,
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Debug)]
pub struct Import {
    pub module: String,
    pub line: usize,
    pub column: usize,
}

impl Import {
    pub fn module_root(&self) -> String {
        self.module.split(':').next().unwrap_or(&self.module).to_string()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Namespace {
    Property,
    Environment,
}

#[derive(Clone, Debug)]
pub struct Fallback {
    pub namespace: Namespace,
    pub key: String,
    pub value: String,
    pub conditional: bool,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug)]
pub struct Stated {
    pub file: String,
    pub family: Family,
    pub package: String,
    pub formats: Vec<Format>,
    pub sources: Vec<Listed>,
    pub restatements: Vec<Listed>,
    pub imports: Vec<String>,
    pub libraries: Vec<Import>,
    pub shapes: super::shapes::Shapes,
    pub defaults: Vec<Fallback>,
    pub blocks: Vec<super::hooks::Block>,
    pub written: Vec<super::blocks::Written>,
    pub copies: Vec<super::provided::Copy>,
}

impl Stated {
    pub fn new(file: &str, family: Family, package: String) -> Stated {
        Stated {
            file: file.to_string(),
            family,
            package,
            formats: Vec::new(),
            sources: Vec::new(),
            restatements: Vec::new(),
            imports: Vec::new(),
            libraries: Vec::new(),
            shapes: Default::default(),
            defaults: Vec::new(),
            blocks: Vec::new(),
            written: Vec::new(),
            copies: Vec::new(),
        }
    }
}

pub fn family(file: &str) -> Option<Family> {
    let (_, extension) = file.rsplit_once('.')?;
    match extension {
        "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" => Some(Family::Script),
        "java" => Some(Family::Java),
        "rs" => Some(Family::Rust),
        _ => None,
    }
}

pub fn value_set(mut values: Vec<String>) -> Option<Vec<String>> {
    values.sort();
    values.dedup();
    (values.len() >= MINIMUM_VALUES).then_some(values)
}

const TEST_FOLDERS: &[&str] =
    &["test", "tests", "__tests__", "__mocks__", "fixtures", "test-support", "testFixtures", "benches"];

pub fn is_test(file: &str) -> bool {
    let (folders, name) = file.rsplit_once('/').map_or(("", file), |(folders, name)| (folders, name));
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    folders.split('/').any(|folder| TEST_FOLDERS.contains(&folder))
        || stem.ends_with(".test")
        || stem.ends_with(".spec")
        || (name.ends_with(".java") && (stem.ends_with("Test") || stem.ends_with("Tests") || stem.ends_with("IT")))
}

pub fn is_generated(text: &str) -> bool {
    text.lines().take(5).any(|line| line.contains("@generated") || line.contains("DO NOT EDIT"))
}

const MANIFESTS: &[&str] = &["package.json", "pom.xml", "build.gradle", "build.gradle.kts", "Cargo.toml"];

pub fn package_of(project: &Path, file: &str) -> String {
    let mut folder = file;
    while let Some((parent, _)) = folder.rsplit_once('/') {
        folder = parent;
        if MANIFESTS.iter().any(|manifest| project.join(folder).join(manifest).is_file()) {
            return folder.to_string();
        }
    }
    String::new()
}
