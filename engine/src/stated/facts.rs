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

const TEST_FOLDERS: &[&str] = &[
    "test",
    "tests",
    "__tests__",
    "__mocks__",
    "fixtures",
    "test-support",
    "testFixtures",
    "benches",
];

/// The endings of a script's name that test runners and frameworks give to tests, and `.test-support`, which names a
/// helper that only tests import. `x.e2e-spec.ts` and `x.integration-test.ts` need the dot: a plain `ab-test.ts` or
/// `openapi-spec.ts` is as often production code.
fn names_script_test(stem: &str) -> bool {
    let kind = stem.rsplit_once('.').map_or("", |(_, kind)| kind);
    let is_test_kind = ["test", "spec"].iter().any(|end| {
        kind.strip_suffix(end)
            .is_some_and(|before| before.is_empty() || before.ends_with('-'))
    });
    is_test_kind || ["e2e", "test-support"].contains(&kind) || stem.ends_with("_test") || stem.ends_with("_spec")
}

pub fn is_test(file: &str) -> bool {
    let (folders, name) = file
        .rsplit_once('/')
        .map_or(("", file), |(folders, name)| (folders, name));
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    folders.split('/').any(|folder| TEST_FOLDERS.contains(&folder))
        || stem.ends_with(".test")
        || stem.ends_with(".spec")
        || (family(file) == Some(Family::Script) && names_script_test(stem))
        || (name.ends_with(".java") && (stem.ends_with("Test") || stem.ends_with("Tests") || stem.ends_with("IT")))
}

pub fn is_generated(text: &str) -> bool {
    text.lines()
        .take(5)
        .any(|line| line.contains("@generated") || line.contains("DO NOT EDIT"))
}

const MANIFESTS: &[&str] = &[
    "package.json",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "Cargo.toml",
];

pub fn package_of(project: &Path, file: &str) -> String {
    let mut folder = file;
    while let Some((parent, _)) = folder.rsplit_once('/') {
        folder = parent;
        if MANIFESTS
            .iter()
            .any(|manifest| project.join(folder).join(manifest).is_file())
        {
            return folder.to_string();
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::is_test;

    #[test]
    fn a_script_is_a_test_by_the_names_that_runners_and_frameworks_give() {
        let tests = [
            "src/user.test.ts",
            "src/user.spec.tsx",
            "src/Card.test.vue",
            "src/app.e2e-spec.ts",
            "src/login.e2e.ts",
            "src/consent.int-spec.ts",
            "src/api.integration-test.mts",
            "src/user_test.ts",
            "src/user_spec.js",
            "src/relay-http.test-support.ts",
            "src/test-support/relay.ts",
        ];
        for file in tests {
            assert!(is_test(file), "{file}");
        }
    }

    #[test]
    fn production_code_with_a_like_name_is_no_test() {
        let production = [
            "src/user.ts",
            "src/ab-test.ts",
            "src/openapi-spec.ts",
            "src/latest.ts",
            "src/user.latest.ts",
            "src/user.inspec.ts",
            "src/test-support.ts",
            "src/e2e.ts",
            "src/hardware_test.rs",
            "src/user_test.java",
        ];
        for file in production {
            assert!(!is_test(file), "{file}");
        }
    }
}
