//! Facts that a file's path answers: what the layout says about it, and whether it is where a program is put together.
use super::project::is_true;
use super::{Asked, Fact};
use crate::typescript::js_regex::JsRegex;
use crate::typescript::runner::layout::roots::{is_project_root, prefix_alternatives};
use crate::typescript::runner::policy::Policy;
use regex::Regex;
use std::path::Path;
use std::sync::{Arc, LazyLock};

type Answered = Result<Vec<Fact>, String>;

const CONTAINER_FIXTURE: &str = "container-teardown.ts";
const FEATURES: &str = "main/features";
const INTEGRATION: &str = "integration";

fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("pattern")
}

static COMPOSITION_ROOT: LazyLock<Regex> = LazyLock::new(|| {
    let file = r"(?:main|server|composition-root)\.[cm]?[jt]sx?";
    pattern(&format!(
        r"(?:^|/)(?:main/(?:{file}|composition-root/[^\n\r\u{{2028}}\u{{2029}}]+)|src/{file})$"
    ))
});
static ENTRY_FILE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"(?:^|/)(?:main|server|composition-root|composition_root|manage|wsgi|asgi|cli|app|application|celery|",
        r"bootstrap|worker)\.[cm]?[jt]sx?$"
    ))
});
static DOMAIN: LazyLock<Regex> = LazyLock::new(|| pattern("(?:^|/)domain/"));
static TEST_SETUP: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"(?i)^(?:setup[-_.]?tests?|tests?[-_.]?setup|setup[-_.]?(?:jest|vitest)|(?:jest|vitest)[-_.]?setup)",
        r"(?:[-_.][a-z0-9_.-]*)?$"
    ))
});
static NOT_PRODUCTION: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"(?i)(?:^|[/\\._-])(?:tests?|__tests__|specs?|stories|story|storybook|examples?|fixtures?|mocks?|__mocks__|",
        r"seeds?|docs?|documentation|templates?|demos?|samples?|e2e|playground|cypress|playwright)(?:[/\\._-]|$)"
    ))
});
static POLICY_TEST: LazyLock<Regex> = LazyLock::new(|| pattern(r"\.policy\.test\.[cm]?[jt]s$"));

fn fact(name: &'static str, holds: bool) -> Fact {
    (name, holds.to_string())
}

/// `new RegExp(source).test(file)` for a pattern among the options, `None` without one.
fn matches_own(asked: &Asked, option: &str) -> Result<Option<bool>, String> {
    let Some(source) = asked.option(option).and_then(|pattern| pattern.as_str()) else {
        return Ok(None);
    };
    let units: Vec<u16> = asked.file.encode_utf16().collect();
    let pattern = asked
        .project
        .patterns
        .of(source, || JsRegex::new(source, "").map(Arc::new));
    pattern
        .and_then(|pattern| pattern.test(&units))
        .map(Some)
        .ok_or_else(|| format!("{option}: {source:?} is not a regular expression the engine can read"))
}

fn is_composition_root(asked: &Asked) -> Result<bool, String> {
    Ok(COMPOSITION_ROOT.is_match(asked.file) || matches_own(asked, "compositionRootPattern")? == Some(true))
}

pub fn composition_root(asked: &Asked) -> Answered {
    Ok(vec![fact("composition-root", is_composition_root(asked)?)])
}

pub fn console(asked: &Asked) -> Answered {
    let allowed = is_true(asked.option("allowStandardStreams")) || is_composition_root(asked)?;
    Ok(vec![fact("streams-allowed", allowed)])
}

/// Entry points that the options name are not counted here: the caller answers for them once a finding asks.
pub fn root_file(asked: &Asked) -> Answered {
    let named_so = ENTRY_FILE.is_match(asked.file) && !DOMAIN.is_match(asked.file);
    Ok(vec![fact("root-file", named_so || is_composition_root(asked)?)])
}

fn is_setup_file(file: &str) -> bool {
    let stem = Path::new(file).file_stem().map(|stem| stem.to_string_lossy());
    stem.is_some_and(|stem| TEST_SETUP.is_match(&stem))
}

pub fn process_access(asked: &Asked) -> Answered {
    let relative = asked.project.runner_path(asked.file);
    let writes = asked.project.layout.is_test_file(&relative)
        || is_setup_file(asked.file)
        || asked.project.setup_files.contains(&relative);
    Ok(vec![
        fact("composition-root", is_composition_root(asked)?),
        fact("test-setup", writes),
    ])
}

pub fn fixture(asked: &Asked) -> Answered {
    Ok(vec![fact(
        "fixture",
        asked.project.layout.is_test_fixture(asked.file, ""),
    )])
}

pub fn container_fixture(asked: &Asked) -> Answered {
    let is_fixture = asked.project.layout.is_test_fixture(asked.file, CONTAINER_FIXTURE);
    Ok(vec![fact("fixture", is_fixture)])
}

/// The name of the feature that the file is the contract of.
pub fn feature(asked: &Asked) -> Answered {
    let index = asked.project.contract.get_or_init(|| {
        let sources = prefix_alternatives(&asked.project.layout.source_roots);
        pattern(&format!(r"(?:^|/)(?:{sources}){FEATURES}/[^/]+/index\.[cm]?[jt]sx?$"))
    });
    let folder = Path::new(asked.file).parent().and_then(Path::file_name);
    let feature = folder.filter(|_| index.is_match(asked.file));
    let feature = feature.map(|name| name.to_string_lossy().into_owned());
    Ok(vec![("feature", feature.unwrap_or_default())])
}

pub fn integration(asked: &Asked) -> Answered {
    let project = asked.project;
    let inside = project.layout.test_roots.iter().any(|root| {
        if is_project_root(root) {
            project.below_root(asked.file).starts_with(&format!("{INTEGRATION}/"))
        } else {
            asked.file.contains(&format!("/{root}/{INTEGRATION}/"))
        }
    });
    Ok(vec![fact("integration", inside)])
}

pub fn production(asked: &Asked) -> Answered {
    let relative = asked.project.below_root(asked.file);
    Ok(vec![fact("production", !NOT_PRODUCTION.is_match(&relative))])
}

/// Where a rule finds which files of the program are test sources.
pub fn test_sources(asked: &Asked) -> Answered {
    Ok(vec![("test-sources", asked.project.described_at.clone())])
}

pub fn relative_path(asked: &Asked) -> Answered {
    Ok(vec![("path", asked.project.below_root(asked.file))])
}

pub fn runnable(asked: &Asked) -> Answered {
    let relative = asked.project.runner_path(asked.file);
    Ok(vec![fact(
        "runnable",
        asked.project.layout.is_runnable_test_file(&relative),
    )])
}

fn project_runner(policy: &Policy) -> &str {
    let named = |key: &str| policy.at(&["tools", "tests", key]).as_str();
    named("runner").or_else(|| named("detectedRunner")).unwrap_or("vitest")
}

/// Whether the project's own runner collects the file by its path. For any other file the caller answers, once a
/// finding asks: another runner may collect it, or a test may import it.
pub fn collected(asked: &Asked) -> Answered {
    let project = asked.project;
    let runner = asked.option("runner").and_then(|runner| runner.as_str());
    let is_own = runner.is_none_or(|runner| runner == project_runner(&project.policy));
    let collected = is_own && project.layout.is_runner_test_file(&project.runner_path(asked.file));
    Ok(vec![fact("collected", collected)])
}

pub fn exempt(asked: &Asked) -> Answered {
    let layout = &asked.project.layout;
    let relative = asked.project.below_root(asked.file);
    let is_test = layout.is_runner_test_file(&relative) || layout.is_runner_test_file(asked.file);
    let whole = layout.test_roots.iter().any(|root| is_project_root(root));
    if whole || !is_test || layout.is_end_to_end_test(&relative) {
        return Ok(vec![fact("exempt", true)]);
    }
    let named = matches_own(asked, "exemptPattern")?.unwrap_or_else(|| {
        let mut roots = layout.test_roots.iter();
        POLICY_TEST.is_match(asked.file) || roots.any(|root| asked.file.contains(&format!("/{root}/contract/")))
    });
    Ok(vec![fact("exempt", named)])
}
