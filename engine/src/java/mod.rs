pub mod bytecode;
pub mod errorprone;
pub mod checkstyle;
pub mod cpd;
pub mod effects;
pub mod spring_arch;
pub mod reuse;
pub mod design_facts;
pub mod structure;
pub(crate) mod spotbugs;
pub(crate) mod selection;
mod facts;
mod annotations_run;
pub(crate) mod grammar;
pub(crate) mod fields;
mod flow;
mod helpers;
pub mod javac;
mod magic_number;
mod naming;
mod pmd_sample;
mod statements;
pub(crate) mod pmd;
mod thread_local_setters;
mod thread_locals;
mod typed_rules;
pub(crate) mod types;
mod visibility;

use crate::engine::source::SourceFile;
use crate::engine::{FileFacts, FileRule, Language, Options, Project};

pub struct Java;

/// The id of the rule that runs the `--xpath-rules` file.
pub const XPATH_RULES: &str = "_XPath";

impl Java {
    /// Every rule but the XPath rules of `--xpath-rules`, which are read only for a run.
    pub fn built_in() -> Vec<Box<dyn FileRule>> {
        let mut rules: Vec<Box<dyn FileRule>> = vec![
            Box::new(magic_number::MagicNumber),
            Box::new(visibility::VisibilityModifier),
        ];
        rules.push(Box::new(checkstyle::Checkstyle));
        rules.extend(naming::rules());
        rules.extend(statements::rules());
        rules.extend(pmd_sample::rules());
        rules.extend(typed_rules::rules());
        rules.push(Box::new(thread_locals::ThreadLocalNeverRemoved::default()));
        rules.push(Box::new(errorprone::ErrorProne));
        rules.push(Box::new(errorprone::call_audit::CallAudit));
        rules.push(Box::new(spotbugs::SpotBugs::default()));
        rules.push(Box::new(javac::rule::JavacNames));
        rules.push(Box::new(javac::lint::JavacLint));
        rules.push(Box::new(pmd::dump::TreeDump));
        rules
    }
}

impl Language for Java {
    fn id(&self) -> &'static str { "java" }
    fn extensions(&self) -> &'static [&'static str] { &["java"] }
    fn grammar(&self) -> tree_sitter::Language { tree_sitter_java::LANGUAGE.into() }
    /// Text the grammar parses in place of the file, same length: see `grammar::masked`.
    fn grammar_text(&self, text: &str) -> Option<String> { grammar::masked(text) }
    fn names(&self, text: &str, tree: &tree_sitter::Tree) -> crate::engine::source::Names { grammar::names::escaped(text, tree) }
    fn broken(&self, file: &SourceFile) -> bool {
        file.tree.root_node().has_error() || grammar::literals::has_invalid_literal(file) || grammar::escapes::cut_line_comment(&file.text)
    }
    fn rules(&self) -> Vec<Box<dyn FileRule>> {
        let mut rules = Java::built_in();
        match pmd::rules::XPathRules::from_env() {
            Some(rules_from_file) => rules.push(Box::new(rules_from_file)),
            None if crate::custom::java::active() => rules.push(Box::new(pmd::rules::XPathRules::none())),
            None => {}
        }
        rules
    }
    fn facts(&self, file: &SourceFile) -> FileFacts { facts::facts(file) }
    fn outline(&self, file: &SourceFile) -> Option<String> { Some(types::project::outline(file)) }
    fn project(&self, files: &[SourceFile], options: &Options, needed: bool) -> Box<Project> {
        if needed { Box::new(types::project::build(files, options)) } else { Box::new(options.test_only) }
    }
}

pub(crate) fn test_only(project: &Project) -> bool {
    project
        .downcast_ref::<bool>()
        .copied()
        .or_else(|| project.downcast_ref::<types::project::JavaProject>().map(|p| p.index.test_only))
        .unwrap_or(false)
}
