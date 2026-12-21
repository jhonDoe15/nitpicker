//! Language-neutral core: a language plugs in a grammar, file rules and project passes.
pub mod encoding;
pub mod finding;
pub mod guard;
pub mod nodes;
pub mod report;
pub mod request;
pub mod run_file;
pub mod runner;
pub mod session;
pub mod settings;
pub mod source;
pub mod stop;

use finding::Finding;
use source::SourceFile;

/// A check that looks at one parsed file. Runs in parallel across files.
pub trait FileRule: Sync + Send {
    fn id(&self) -> &'static str;
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>);
    /// Rules that need whole-project knowledge (types, for instance) override this one.
    fn needs_project(&self) -> bool {
        false
    }
    fn check_in(&self, file: &SourceFile, _project: &Project, out: &mut Vec<Finding>) {
        self.check(file, out);
    }
    /// Whether the rule runs, given the ids `--rules` names (none: every rule whose id does not start with `_`).
    fn selected(&self, only: Option<&[String]>) -> bool {
        only.map_or(!self.id().starts_with('_'), |ids| ids.iter().any(|id| id == self.id()))
    }
    /// Called once after every file was checked, for findings that hang on what other files hold.
    fn finish(&self, _project: &Project, _out: &mut Vec<Finding>) {}
}

/// Whatever a language knows about the whole project; rules of that language downcast it.
pub type Project = dyn std::any::Any + Send + Sync;

#[derive(Default)]
pub struct Options {
    pub classpath: Vec<std::path::PathBuf>,
    /// The entries of `--classpath` that SpotBugs can load (`--spotbugs-classpath`). `None`: all of them. Classes of the
    /// other entries are hidden from the `_seen` lookups of the type index. An empty list hides every entry.
    pub spotbugs_classpath: Option<Vec<std::path::PathBuf>>,
    /// The module path of the compile (`--module-path`): looked up before the class path, and each module's declaration is read.
    pub module_path: Vec<std::path::PathBuf>,
    /// The Java release the sources are compiled for (`--release`), when it is older than the JDK: the library of that release is used.
    pub release: Option<u32>,
    /// The Java language level of the sources (`-source`), when no `--release` gives it.
    pub source: Option<u32>,
    /// javac ran Lombok over the sources: source classes have the members Lombok writes, and `val` infers a local's type.
    pub lombok: bool,
    /// The Lombok version of the processor path (`--lombok-version`, the `Lombok-Version` line of the jar's manifest).
    pub lombok_version: Option<String>,
    /// The build's class directories for the sources: with `lombok`, the members Lombok wrote are read from them.
    pub classes: Vec<std::path::PathBuf>,
    /// `--audit-calls`: class directories whose invoke instructions the `_CallAudit` rule compares with the methods the
    /// engine resolves, line by line. A development mode; not part of a normal run.
    pub audit_calls: Vec<std::path::PathBuf>,
    /// The compile runs with `-XDandroidCompatible=true`.
    pub android_compatible: bool,
    /// The sources are test code only: Error Prone's `-XepCompilingTestOnlyCode`.
    pub test_only: bool,
    /// The character set of the sources (`--encoding`, javac's `-encoding`), when it is not UTF-8.
    pub encoding: Option<encoding::Charset>,
    /// The settings that differ between the source sets of a build.
    pub request: request::Request,
}

/// Facts a language extracts from one file for whole-project passes (duplicates, metrics).
#[derive(Default)]
pub struct FileFacts {
    pub tokens: Vec<source::Token>,
    pub functions: Vec<FunctionMetric>,
}

#[derive(serde::Serialize, Clone)]
pub struct FunctionMetric {
    pub file: String,
    pub name: String,
    pub line: usize,
    pub lines: usize,
    pub cyclomatic: u32,
    pub parameters: u32,
    pub max_nesting: u32,
}

/// What a language provides to the engine. Adding Kotlin, Python or Go means one more impl.
pub trait Language: Sync + Send {
    fn id(&self) -> &'static str;
    fn extensions(&self) -> &'static [&'static str];
    fn grammar(&self) -> tree_sitter::Language;
    fn rules(&self, options: &Options) -> Vec<Box<dyn FileRule>>;
    fn facts(&self, file: &SourceFile) -> FileFacts;
    /// The text to hand to the grammar when it cannot take the file as written. Byte offsets must stay the same.
    fn grammar_text(&self, _text: &str) -> Option<String> {
        None
    }
    /// The names the language reads other than as written, such as identifiers with escapes.
    fn names(&self, _text: &str, _tree: &tree_sitter::Tree) -> super::engine::source::Names {
        super::engine::source::Names::default()
    }
    /// Whether the file does not parse: the grammar's errors, and what the language rejects that the grammar accepts.
    fn broken(&self, file: &SourceFile) -> bool {
        file.tree.root_node().has_error()
    }
    /// The file with everything blanked that the project pass does not read (method bodies, for instance),
    /// byte for byte as long as the file. `None` keeps the file as it is.
    fn outline(&self, _file: &SourceFile) -> Option<String> {
        None
    }
    fn project(&self, _files: &[SourceFile], _options: &Options, _needed: bool) -> Box<Project> {
        Box::new(())
    }
}
