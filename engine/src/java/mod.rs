pub mod bytecode;
pub mod repeats;
pub mod context;
pub mod errorprone;
pub mod checkstyle;
pub mod cpd;
pub mod effects;
pub mod index;
pub mod class_graph;
pub mod jar_annotations;
pub mod forbidden_apis;
mod git_environment;
pub mod spring_arch;
pub mod reuse;
pub mod design_facts;
pub mod module;
pub mod structure;
pub mod calls;
pub(crate) mod spotbugs;
pub(crate) mod selection;
mod facts;
mod annotations_run;
mod bound_parameters;
pub(crate) mod grammar;
pub(crate) mod fields;
mod async_verify;
mod flow;
pub(crate) mod helpers;
pub mod javac;
mod live_jobs;
mod magic_number;
mod naming;
mod pmd_sample;
mod serial_fixtures;
pub mod security_matchers;
pub mod settings;
mod private_reflection;
mod statements;
pub(crate) mod pmd;
mod thread_local_setters;
mod thread_locals;
pub mod validation;
mod typed_rules;
pub(crate) mod types;
#[cfg(test)]
mod test_run;
mod visibility;
mod wiring;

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
        rules.push(Box::new(private_reflection::ReflectionOnPrivateMemberInTest));
        rules.push(Box::new(async_verify::UnawaitedAsyncVerificationInTest::default()));
        rules.push(Box::new(git_environment::GitWithInheritedEnvironmentInTest));
        rules.push(Box::new(live_jobs::LiveScheduledJobInTest::default()));
        rules.push(Box::new(wiring::BypassedCollaborator));
        rules.push(Box::new(wiring::HttpClientWithoutBootBuilder));
        rules.push(Box::new(wiring::SelfBuiltClient));
        rules.push(Box::new(wiring::HandBuiltBean));
        rules.push(Box::new(security_matchers::SpringSecurityShadowedMatcher));
        rules.push(Box::new(validation::ConfigurationPropertiesNotValidated::default()));
        rules.push(Box::new(validation::NestedConstraintsNotCascaded::default()));
        rules.push(Box::new(validation::ValidationProviderMissing::default()));
        rules.push(Box::new(validation::ServiceConstraintsNotValidated::default()));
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
    fn rules(&self, options: &Options) -> Vec<Box<dyn FileRule>> {
        let mut rules = Java::built_in();
        match pmd::rules::XPathRules::from_env(&options.request) {
            Some(rules_from_file) => rules.push(Box::new(rules_from_file)),
            None if crate::custom::java::active(options.request.custom_java.as_deref()) => rules.push(Box::new(pmd::rules::XPathRules::none(&options.request))),
            None => {}
        }
        rules
    }
    fn facts(&self, file: &SourceFile) -> FileFacts { facts::facts(file) }
    fn outline(&self, file: &SourceFile) -> Option<String> { Some(types::project::outline(file)) }
    fn project(&self, files: &[SourceFile], options: &Options, needed: bool) -> Box<Project> {
        if needed { Box::new(types::project::build(files, options)) } else { Box::new(()) }
    }
}
