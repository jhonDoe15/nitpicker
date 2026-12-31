mod annotations_run;
mod async_verify;
pub mod back_references;
mod bound_parameters;
pub mod bytecode;
pub mod calls;
pub mod check_keys;
pub mod checkstyle;
pub mod class_graph;
pub mod class_usage;
pub mod context;
pub mod cpd;
pub mod declarations;
pub mod design_facts;
pub mod doc_comments;
pub mod effects;
pub mod errorprone;
mod facts;
pub(crate) mod fields;
mod flow;
pub mod forbidden_apis;
pub mod formatter;
mod git_environment;
pub(crate) mod grammar;
pub(crate) mod helpers;
pub mod index;
pub mod jar;
pub mod jar_annotations;
pub(crate) mod java_regex;
pub mod javac;
mod live_jobs;
mod magic_number;
mod members;
pub mod module;
mod naming;
pub(crate) mod pmd;
mod pmd_sample;
mod private_reflection;
pub mod repeats;
pub mod reuse;
pub mod review;
pub mod security_matchers;
pub(crate) mod selection;
mod serial_fixtures;
pub mod settings;
pub(crate) mod spotbugs;
pub mod source_text;
pub mod sources;
pub mod spring_arch;
mod statements;
pub mod structure;
pub mod suppressions;
#[cfg(test)]
mod test_run;
mod thread_local_setters;
mod thread_locals;
mod tokens;
mod typed_rules;
pub(crate) mod types;
pub mod validation;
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
        rules.push(Box::new(checkstyle::added::CheckstyleAdded::default()));
        rules.extend(checkstyle::layout::rules());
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
    fn id(&self) -> &'static str {
        "java"
    }
    fn extensions(&self) -> &'static [&'static str] {
        &["java"]
    }
    fn grammar(&self) -> tree_sitter::Language {
        tree_sitter_java::LANGUAGE.into()
    }
    /// Text the grammar parses in place of the file, same length: see `grammar::masked`.
    fn grammar_text(&self, text: &str) -> Option<String> {
        grammar::masked(text)
    }
    fn names(&self, text: &str, tree: &tree_sitter::Tree) -> crate::engine::source::Names {
        grammar::names::escaped(text, tree)
    }
    fn broken(&self, file: &SourceFile) -> bool {
        file.tree.root_node().has_error()
            || grammar::literals::has_invalid_literal(file)
            || grammar::escapes::cut_line_comment(&file.text)
            || grammar::modules::unknown_import(file)
    }
    fn rules(&self, options: &Options) -> Vec<Box<dyn FileRule>> {
        let mut rules = Java::built_in();
        if let Some(listed) = checkstyle::added::CheckstyleAdded::listed(&options.request) {
            rules.retain(|rule| rule.id() != listed.id());
            rules.push(Box::new(listed));
        }
        match pmd::rules::XPathRules::from_env(&options.request) {
            Some(rules_from_file) => rules.push(Box::new(rules_from_file)),
            None if crate::custom::java::active(options.request.custom_java.as_deref()) => {
                rules.push(Box::new(pmd::rules::XPathRules::none(&options.request)));
            }
            None => {}
        }
        rules
    }
    fn facts(&self, file: &SourceFile) -> FileFacts {
        facts::facts(file)
    }
    fn outline(&self, file: &SourceFile) -> Option<String> {
        Some(types::project::outline(file))
    }
    fn project(&self, files: &[SourceFile], options: &Options, needed: bool) -> Box<Project> {
        if needed {
            Box::new(types::project::build(files, options))
        } else {
            Box::new(())
        }
    }
}
