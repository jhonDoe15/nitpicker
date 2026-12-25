//! `no-mocking-subject-under-test`: a module mock of a module the test file imports at runtime. Whether that module
//! is production code depends on the project layout, so each candidate carries a `production-subject` condition.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_runtime::production_runtime::is_runtime_import;
use crate::typescript::rules::test_runtime::runner_apis::{Apis, member_name, module_mocks};
use crate::typescript::rules::testing_library::nodes::string_literal;
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;

const RULE: &str = "no-mocking-subject-under-test";
const CONDITION: &str = "production-subject";
static INFRASTRUCTURE_SEAM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|[/.-])(?:fixtures?|infrastructure|seams?)(?:[/.-]|$)").expect("seam pattern"));

static SCRIPT_EXTENSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.[cm]?[jt]sx?$").expect("extension"));
static TEST_SUFFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\.(?:test|spec|e2e-spec|e2e|unit|integration)$").expect("suffix"));

fn comparable(name: &str) -> String {
    name.chars()
        .filter(|character| !matches!(character, '-' | '_' | '.'))
        .collect::<String>()
        .to_lowercase()
}

fn base_name(path: &str) -> &str {
    path.trim_end_matches('/').rsplit(['/', '\\']).next().unwrap_or(path)
}

/// `testSubjectName`: the test file's name without its extension and test suffix, the module it tests.
fn test_subject_name(path: &str) -> String {
    let stem = SCRIPT_EXTENSION.replace(base_name(path), "");
    comparable(&TEST_SUFFIX.replace(&stem, ""))
}

/// `moduleName`: a mocked module's name, the folder's for an `index` module.
fn module_name(source: &str) -> String {
    let stem = SCRIPT_EXTENSION.replace(base_name(source), "").into_owned();
    if stem != "index" {
        return comparable(&stem);
    }
    let folder = source
        .trim_end_matches('/')
        .rsplit_once('/')
        .map(|(folder, _)| folder)
        .unwrap_or("");
    comparable(base_name(folder))
}

fn loaded_module(node: Node) -> Option<Option<String>> {
    let callee = node.node("callee")?;
    let name = if callee.is("Identifier") {
        callee.name().map(|name| name.into_owned())
    } else {
        member_name(callee)
    }?;
    matches!(name.as_str(), "require" | "importActual" | "requireActual")
        .then(|| string_literal(node.nodes("arguments").first().copied()))
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let mut apis = Apis::new();
    let mut imported = BTreeSet::new();
    let mut loaded: Vec<Option<String>> = Vec::new();
    let mut mocks: Vec<(u32, u32, String)> = Vec::new();
    for node in view.nodes() {
        apis.observe(node);
        if node.is("ImportDeclaration") {
            let source = string_literal(node.node("source"))
                .filter(|source| is_runtime_import(node) && !INFRASTRUCTURE_SEAM.is_match(source));
            imported.extend(source);
        } else if node.is("ImportExpression") {
            loaded.push(string_literal(node.node("source")));
        } else if node.is("CallExpression") {
            loaded.extend(loaded_module(node));
            mocks.extend(
                module_mocks(&apis, node)
                    .into_iter()
                    .flatten()
                    .map(|name| (node.start(), node.end(), name)),
            );
        }
    }
    let subject = test_subject_name(context.file.path);
    for (start, end, source) in mocks.into_iter().filter(|(_, _, source)| imported.contains(source)) {
        let message = format!("Do not mock the production subject {source}.");
        let named_subject = module_name(&source) == subject;
        if !named_subject && loaded.iter().any(|module| module.as_deref() != Some(source.as_str())) {
            continue;
        }
        let mut conditions = vec![(CONDITION.into(), source.clone())];
        if !named_subject {
            conditions.extend(
                imported
                    .iter()
                    .filter(|other| **other != source)
                    .map(|other| ("other-import-is-not-production".into(), other.clone())),
            );
        }
        context.report_when(RULE, start, Some(end), message, conditions);
    }
}
