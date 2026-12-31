//! What the rules of nitpicker's plugin are told about a file that its text does not say: its place in the project, the
//! manifests and libraries around it, the names beside it. A file's settings name the project (`project=<request>`)
//! and, for each such rule, its options (`facts:<rule>=<options>`); `answer` puts the answers in their place, one
//! setting `<rule>.<fact>=<answer>` each.
mod casing;
mod packages;
mod places;
mod project;
#[cfg(test)]
pub mod tests;
mod timeouts;

use crate::typescript::rules::{Listed, Setting};
use packages::{dependencies, libraries, load_strategy};
pub use project::{Project, lexical, project_at};
use rayon::prelude::*;
use rustc_hash::FxHashSet;
use serde_json::Value;

const PROJECT: &str = "project=";
const FACTS: &str = "facts:";

type Fact = (&'static str, String);

/// One rule's question about one file.
struct Asked<'a> {
    project: &'a Project,
    /// The file's absolute path, with `/` between the folders.
    file: &'a str,
    options: &'a [Value],
}

impl Asked<'_> {
    fn option(&self, name: &str) -> Option<&Value> {
        self.options.first()?.get(name)
    }
}

type Answer = fn(&Asked) -> Result<Vec<Fact>, String>;

const RULES: &[(&str, Answer)] = &[
    ("bounded-container-teardown", places::container_fixture),
    ("container-pause-requires-finally-unpause", places::container_fixture),
    ("contract-infrastructure-type", places::feature),
    ("effect-no-manual-error-tag", libraries::effect),
    ("effect-no-manual-tag-comparison", libraries::effect),
    ("effect-no-manual-tagged-construction", libraries::effect),
    ("effect-no-service-constructor-imports", libraries::effect),
    ("effect-prefer-match", libraries::effect),
    ("file-name-casing", casing::facts),
    ("integration-test-uses-approved-harness", places::integration),
    ("no-branch-in-composition-root", places::composition_root),
    ("no-dev-dependency-in-production", dependencies::facts),
    ("no-dropped-log-arguments", libraries::loggers),
    ("no-dual-write", places::test_sources),
    ("no-fixed-sleep-synchronization", places::fixture),
    ("no-handwritten-boundary-guard", libraries::boundary_guard),
    ("no-interpolated-log-message", libraries::loggers),
    ("no-interval-polling-in-tests", places::fixture),
    ("no-io-in-loop", places::test_sources),
    ("no-lookup-per-element", places::test_sources),
    (
        "no-managed-resource-construction-outside-composition-roots",
        places::composition_root,
    ),
    ("no-module-level-mutable-state", places::composition_root),
    ("no-multiple-collection-joins", load_strategy::facts),
    ("no-placeholder-implementation", places::production),
    ("no-process-access-outside-composition-root", places::process_access),
    ("no-production-console", places::console),
    ("no-query-per-parent", places::test_sources),
    ("no-raised-test-timeout", timeouts::ceilings),
    ("no-remote-call-in-transaction", places::test_sources),
    ("no-remote-call-under-lock", places::test_sources),
    ("no-retry-without-idempotency", places::test_sources),
    ("no-service-locator", places::root_file),
    ("no-stale-retry-after-conflict", places::test_sources),
    ("no-test-helpers-in-source", places::relative_path),
    ("no-uncollected-tests", places::collected),
    ("no-undefined-only-env-check", places::composition_root),
    ("no-unisolated-job-loop", places::test_sources),
    ("no-unknown-in-domain", libraries::phrase),
    ("no-unused-dom-environment", places::runnable),
    ("release-listeners-on-close", places::composition_root),
    ("require-test-process-timeout", timeouts::of_a_test),
    ("structured-catch-logging", libraries::logger_shapes),
    ("test-must-use-production-runtime", places::exempt),
    ("unbounded-fan-out", places::test_sources),
];

/// A setting `facts:<rule>=<options>`, read once for the files that share it.
struct Question {
    rule: &'static str,
    answer: Answer,
    options: Vec<Value>,
}

fn question(setting: &str) -> Result<Option<Question>, String> {
    let Some((rule, options)) = setting.strip_prefix(FACTS).and_then(|asked| asked.split_once('=')) else {
        return Ok(None);
    };
    let (rule, answer) = RULES
        .iter()
        .find(|(name, _)| *name == rule)
        .ok_or_else(|| format!("the engine is older than this nitpicker: it knows no facts for {rule}"))?;
    let options = serde_json::from_str(options).map_err(|problem| format!("the options of {rule}: {problem}"))?;
    Ok(Some(Question {
        rule,
        answer: *answer,
        options,
    }))
}

/// The questions of all files by their text, so that each is read once.
type Questions = std::collections::HashMap<Setting, Question, rustc_hash::FxBuildHasher>;

fn questions(files: &[Listed]) -> Result<Questions, String> {
    let texts: FxHashSet<&Setting> = files
        .iter()
        .flat_map(|file| &file.settings)
        .filter(|setting| setting.starts_with(FACTS))
        .collect();
    let read = texts.into_iter().filter_map(|text| match question(text) {
        Ok(found) => found.map(|question| Ok((text.clone(), question))),
        Err(problem) => Some(Err(problem)),
    });
    read.collect()
}

fn answered(file: &mut Listed, questions: &Questions, known: &mut FxHashSet<Setting>) -> Result<(), String> {
    let Some(request) = file.settings.iter().find_map(|setting| setting.strip_prefix(PROJECT)) else {
        return Ok(());
    };
    let project = project_at(request)?;
    let path = project.path_of(&file.display);
    let mut settings = Vec::with_capacity(file.settings.len());
    for setting in &file.settings {
        let asked = setting.starts_with(FACTS).then(|| questions.get(setting)).flatten();
        let Some(question) = asked else {
            settings.push(setting.clone());
            continue;
        };
        let asked = Asked {
            project: &project,
            file: &path,
            options: &question.options,
        };
        for (fact, value) in (question.answer)(&asked)? {
            let text = Setting::from(format!("{}.{fact}={value}", question.rule));
            settings.push(known.get(&text).cloned().unwrap_or_else(|| {
                known.insert(text.clone());
                text
            }));
        }
    }
    file.settings = settings;
    Ok(())
}

/// Answers the questions among the settings of the files.
pub fn answer(files: &mut [Listed]) -> Result<(), String> {
    let questions = questions(files)?;
    if questions.is_empty() {
        return Ok(());
    }
    files
        .par_iter_mut()
        .try_for_each_init(FxHashSet::default, |known, file| answered(file, &questions, known))
}
