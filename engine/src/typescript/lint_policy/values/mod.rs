//! The values that a project's policy file, layout and `package.json` give the lint policy.
mod packages;

use super::json::Json;
use super::template::Values;
use super::template::condition::holds;
use crate::typescript::lint_config::Ordered;
use crate::typescript::runner::layout::Layout;
use crate::typescript::runner::layout::excluded::literal_glob;
use crate::typescript::runner::policy::Policy;
use packages::Packages;
use serde_json::Value;
use std::path::Path;

pub struct Project {
    pub values: Values,
    /// The test runner the policy names, whose words the rules use.
    pub runner: Option<String>,
    pub is_javascript: bool,
    /// Whether the project's own ESLint config is part of its lint, which can add rules.
    pub adds_rules: bool,
}

fn texts(value: &Value) -> Vec<String> {
    let items = value.as_array().into_iter().flatten();
    items.filter_map(Value::as_str).map(ToString::to_string).collect()
}

fn nullable(text: Option<&str>) -> Json {
    text.map_or_else(null, Json::from)
}

fn null() -> Json {
    serde_json::from_str("null").expect("null is JSON")
}

fn list(value: &Value) -> Json {
    if value.is_null() {
        null()
    } else {
        Json::from(texts(value).as_slice())
    }
}

fn add_layout(values: &mut Values, layout: &Layout, root: &Path) {
    let globs = &layout.globs;
    let lists: [(&str, &[String]); 12] = [
        ("sourceGlobs", &globs.sources),
        ("testGlobs", &globs.tests),
        ("unitTestGlobs", &globs.unit_tests),
        ("runnableTestGlobs", &globs.runnable_tests),
        ("runnerSourceTestGlobs", &globs.runner_source_tests),
        ("sourceTestDirectoryGlobs", &globs.source_test_directories),
        ("endToEndGlobs", &globs.end_to_end),
        ("excludedGlobs", &globs.excluded),
        ("lintIgnoredGlobs", &globs.lint_ignored),
        ("entryPoints", &layout.entry_points),
        ("sourceRoots", &layout.source_roots),
        ("testRoots", &layout.test_roots),
    ];
    for (name, list) in lists {
        values.set(name, list);
    }
    let on_disk = layout.test_roots.iter().find(|test_root| root.join(test_root).is_dir());
    let test_root = on_disk.or(layout.test_roots.first());
    values.set("testRoot", nullable(test_root.map(String::as_str)));
    values.set("colocatedTests", layout.colocated_tests);
    values.set("javascript", layout.javascript);
}

const DEFAULT_ASSERTIONS: [&str; 4] = ["expect", "assert", "expectTypeOf", "assertType"];

/// What nitpicker measured the project to do, or the project says it does.
fn add_conventions(values: &mut Values, policy: &Policy) {
    let choice = |id: &str| policy.at(&["conventions", id]);
    let import_style = match choice("typescript.typeImports").as_str() {
        Some("inline") => Some("inline-type-imports"),
        Some("separate") => Some("separate-type-imports"),
        Some(_) => None,
        None => Some("separate-type-imports"),
    };
    values.set("typeImportStyle", nullable(import_style));
    let casing = choice("typescript.fileNames").as_str().unwrap_or("kebab-case");
    let mut file_names = vec![("casing".to_string(), Json::from(casing))];
    if !policy.at(&["conventionPins", "typescript.fileNames"]).is_null() {
        file_names.push(("pinned".to_string(), Json::from(true)));
    }
    values.set("fileNames", Json::Object(Ordered(file_names)));
    let is_padded = choice("typescript.blankLines") == "padded";
    values.set("readableSpacing", if is_padded { "error" } else { "off" });
    let mut assertions = DEFAULT_ASSERTIONS.map(ToString::to_string).to_vec();
    assertions.extend(texts(choice("typescript.assertionHelpers")));
    values.set("assertionFunctions", assertions.as_slice());
    values.set("opensTransactions", choice("typescript.transactions") == "used");
    for (name, id) in [
        ("detachedWorkRunners", "typescript.detachedWorkRunners"),
        ("softDeleteFilters", "typescript.softDeleteFilters"),
        ("routeAuth", "typescript.routeAuth"),
    ] {
        values.set(name, texts(choice(id)).as_slice());
    }
}

fn named_runner(policy: &Policy) -> Option<&str> {
    let tests = |field: &str| policy.at(&["tools", "tests", field]).as_str();
    tests("runner").or_else(|| tests("detectedRunner"))
}

fn add_policy(values: &mut Values, policy: &Policy, layout: &Layout) {
    values.set(
        "frameworkDefaultExports",
        texts(policy.at(&["frameworks", "defaultExports"])).as_slice(),
    );
    values.set("casesByTable", !matches!(named_runner(policy), Some("mocha" | "node")));
    values.set("i18nFunctionNames", list(policy.at(&["i18n", "functionNames"])));
    values.set("i18nComponentNames", list(policy.at(&["i18n", "componentNames"])));
    let linted = texts(policy.at(&["playwrightFiles"]))
        .into_iter()
        .filter(|file| layout.is_source_file(file) || layout.is_test_file(file));
    let playwright: Vec<String> = linted.map(|file| literal_glob(&file)).collect();
    values.set("playwrightFiles", playwright.as_slice());
}

/// Which kinds of project it is: the policy decides where it says so, else the packages it names.
fn add_kinds(values: &mut Values, policy: &Policy, packages: &Packages) {
    let enabled = |kind: &str| policy.at(&[kind, "enabled"]).as_bool();
    let is_i18n = !policy.is_javascript() && enabled("i18n").unwrap_or_else(|| packages.supports(&packages::I18N));
    values.set(
        "react",
        enabled("react").unwrap_or_else(|| packages.supports(&packages::REACT)),
    );
    values.set("i18n", is_i18n);
    values.set("nativeApp", packages.names_any(&packages::NATIVE));
    values.set("reactNativeTests", packages.names_any(&packages::NATIVE_TESTING));
    values.set("server", packages.runs_with(&packages::SERVERS));
    values.set("nest", packages.runs_with(&packages::NEST));
    values.set("browserFramework", packages.names_browser_framework());
    values.set("browserAppTool", packages.names_any(&packages::BROWSER_APP_TOOLS));
    values.set("routeHandlers", packages.names_any(&packages::ROUTE_HANDLERS));
    values.set("orms", packages.orms().as_slice());
    values.set("sqlLibrary", nullable(packages.first_of(&packages::SQL_LIBRARIES)));
    let platform = if packages.names_any(&packages::NATIVE) {
        Some("native")
    } else {
        packages.first_of(&["react-dom"]).map(|_| "web")
    };
    values.set("reactPlatform", nullable(platform));
}

/// The policy file as it is, which a rule for tests reads its time limits from.
fn written(policy_file: Option<&Path>) -> Result<Json, String> {
    let Some(file) = policy_file else {
        return Ok(Json::Object(Ordered::default()));
    };
    let unreadable = |problem: String| format!("cannot read the policy {}: {problem}", file.display());
    let text = std::fs::read_to_string(file).map_err(|problem| unreadable(problem.to_string()))?;
    serde_json::from_str(&text).map_err(|problem| unreadable(problem.to_string()))
}

pub fn project(root: &Path, policy_file: Option<&Path>) -> Result<Project, String> {
    let policy = policy_file.map_or_else(|| Ok(Policy::default()), Policy::read)?;
    let layout = Layout::resolve(&policy, root)?;
    let mut values = Values::default();
    add_layout(&mut values, &layout, root);
    add_conventions(&mut values, &policy);
    add_policy(&mut values, &policy, &layout);
    add_kinds(&mut values, &policy, &Packages::of(root));
    values.set("policy", written(policy_file)?);
    Ok(Project {
        values,
        runner: named_runner(&policy).map(ToString::to_string),
        is_javascript: layout.javascript,
        adds_rules: texts(policy.at(&["tools", "eslint", "precedence"])).contains(&"project".to_string()),
    })
}

const RUNNERS: [&str; 4] = ["vitest", "jest", "mocha", "node"];
/// The production policies that a run can leave to the lint, each with the condition of its entries.
const CARRIED: [(&str, &str); 3] = [
    ("eslint-errors", "carriesErrors"),
    ("eslint-logging", "carriesLogging"),
    ("eslint-module-effects", "carriesModuleEffects"),
];

/// The values that follow from those of the project and those Node tells.
pub fn derive(values: &mut Values) -> Result<(), String> {
    let runner = values.of("runner")?.text().unwrap_or_default().to_string();
    if !RUNNERS.contains(&runner.as_str()) {
        return Err(format!("Unknown test runner: {runner}"));
    }
    for known in RUNNERS {
        values.set(known, known == runner);
    }
    let carried = values.list("carried")?.to_vec();
    for (policy, condition) in CARRIED {
        values.set(condition, carried.iter().any(|name| name.text() == Some(policy)));
    }
    let derived = [
        ("browser", "react | browserFramework"),
        (
            "castsEverywhere",
            "!server & react | !server & browserFramework | !server & browserAppTool",
        ),
        ("castsInComponents", "server & react | server & browserFramework"),
    ];
    for (name, condition) in derived {
        let is_set = holds(condition, values)?;
        values.set(name, is_set);
    }
    let sources = values.list("sourceGlobs")?;
    let components = sources
        .iter()
        .map(|glob| Json::List(vec![glob.clone(), Json::from("**/*.{tsx,jsx}")]))
        .collect();
    values.set("componentFiles", Json::List(components));
    let paths = values.list("runnerTestPaths")?.to_vec();
    for name in ["testGlobs", "runnableTestGlobs"] {
        let globs = [values.list(name)?, &paths].concat();
        values.set(name, Json::List(globs));
    }
    Ok(())
}
