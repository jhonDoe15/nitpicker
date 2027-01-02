//! Language-neutral core: a language plugs in a grammar, file rules and project passes.
/// The limit of `function-control-nesting-limit`, as `FUNCTION_STRUCTURE_LIMITS` of the shared policy sets it.
pub const CONTROL_NESTING_LIMIT: u32 = 2;

pub mod cancel;
pub mod collation;
pub mod encoding;
pub mod files;
pub mod finding;
pub mod guard;
pub mod memory;
pub mod nodes;
pub mod report;
pub mod request;
pub mod run_file;
pub mod runner;
pub mod session;
pub mod settings;
pub mod source;
pub mod stop;
pub mod tree;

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
    /// Called once before any file is checked, outside the work of a file, so it may share its work among the threads.
    fn prepare(&self, _project: &Project) {}
    /// Called once after every file was checked, for findings that hang on what other files hold.
    fn finish(&self, _project: &Project, _out: &mut Vec<Finding>) {}
}

/// Whatever a language knows about the whole project; rules of that language downcast it.
pub type Project = dyn std::any::Any + Send + Sync;

/// What a run asks of every language. The settings only one language reads (Java's class path, for instance) are that
/// language's own: it parses them from its flags and reads them back with `language`.
#[derive(Default)]
pub struct Options {
    /// The sources are test code only: Error Prone's `-XepCompilingTestOnlyCode`.
    pub test_only: bool,
    /// The character set of the sources (`--encoding`, javac's `-encoding`), when it is not UTF-8.
    pub encoding: Option<encoding::Charset>,
    /// The settings that differ between the source sets of a build.
    pub request: request::Request,
    /// The settings of the run's language.
    pub language: Option<Box<dyn std::any::Any + Send + Sync>>,
}

impl Options {
    /// The language settings of the run, when they are of type `T`.
    pub fn language<T: 'static>(&self) -> Option<&T> {
        self.language.as_deref()?.downcast_ref()
    }

    /// The language settings of the run, set to `T`'s defaults first when there are none yet.
    pub fn language_mut<T: Default + Send + Sync + 'static>(&mut self) -> &mut T {
        let settings = self.language.get_or_insert_with(|| Box::new(T::default()));
        settings.downcast_mut().expect("the settings of another language")
    }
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
    /// The text to try when the grammar rejects the first one, kept only if it parses. Byte offsets must stay the same.
    fn second_text(&self, _text: &str) -> Option<String> {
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
