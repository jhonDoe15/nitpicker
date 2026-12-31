//! The options of a cruise, as dependency-cruiser normalizes them, and which of them the engine covers. An option it
//! does not know, or a value it does not follow, is a reason to hand the cruise to dependency-cruiser.
use super::patterns::Pattern;
use super::safety::{OPTION_REPETITIONS, is_accepted};
use serde_json::{Map, Value};
use std::collections::HashSet;

/// Options that change nothing the engine answers: how a report looks, and what analysis to leave out of it.
const WITHOUT_EFFECT: [&str; 11] = [
    "tsConfig",
    "reporterOptions",
    "progress",
    "prefix",
    "suffix",
    "outputTo",
    "outputType",
    "skipAnalysisNotInRules",
    "metrics",
    "focusDepth",
    "rulesFile",
];
/// Options the engine follows only where they are not set.
const UNSET: [&str; 16] = [
    "babelConfig",
    "baseDir",
    "cache",
    "collapse",
    "detectJSDocImports",
    "detectProcessBuiltinModuleCalls",
    "experimentalStats",
    "exoticRequireStrings",
    "extraExtensionsToScan",
    "focus",
    "forceDeriveDependents",
    "highlight",
    "knownViolations",
    "maxDepth",
    "reaches",
    "webpackConfig",
];
const MODULE_SYSTEMS: [&str; 4] = ["es6", "cjs", "tsd", "amd"];
/// Extensions that dependency-cruiser resolves to and never reads.
const UNFOLLOWABLE: [&str; 7] = [".json", ".node", ".css", ".sass", ".scss", ".stylus", ".less"];

type Fields = Map<String, Value>;

#[derive(Default)]
pub struct Filter {
    pub path: Option<Pattern>,
    pub dynamic: Option<Value>,
}

impl Filter {
    pub fn matches(&self, text: &str) -> Result<bool, String> {
        self.path.as_ref().map_or(Ok(false), |path| path.test(text))
    }
}

/// Which names count as modules of the platform: those of Node, or the ones a project names.
#[derive(Default)]
pub struct BuiltIns {
    pub instead: Option<Vec<String>>,
    pub added: Vec<String>,
}

pub struct Options {
    pub exclude: Filter,
    pub include_only: Option<Pattern>,
    pub do_not_follow: Option<Pattern>,
    pub unfollowed_types: Vec<String>,
    pub combined_dependencies: bool,
    pub built_ins: BuiltIns,
    pub extensions: Vec<String>,
    pub followable: HashSet<String>,
    /// `skipAnalysisNotInRules`: a cycle no rule asks for is not looked for, so `via` alone leaves nothing out.
    pub skips_unused: bool,
}

/// Whether JavaScript takes the value for true.
pub fn is_set(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn is_unset(value: &Value) -> bool {
    !is_set(value) || value.as_array().is_some_and(Vec::is_empty) || value.as_str() == Some("0")
}

/// A pattern or a list of them, which stand side by side in one; the inner `None` for one that is empty.
pub fn pattern_text(value: &Value) -> Result<Option<String>, String> {
    let text = match value {
        Value::Null => return Ok(None),
        Value::String(text) => text.clone(),
        Value::Array(items) => {
            let texts: Option<Vec<&str>> = items.iter().map(Value::as_str).collect();
            texts
                .ok_or_else(|| format!("the pattern {value} is not text"))?
                .join("|")
        }
        _ => return Err(format!("the pattern {value} is not text")),
    };
    Ok(Some(text).filter(|text| !text.is_empty()))
}

pub fn texts(value: Option<&Value>) -> Result<Vec<String>, String> {
    let Some(value) = value.filter(|value| !value.is_null()) else {
        return Ok(Vec::new());
    };
    let items: Option<Vec<String>> = value
        .as_array()
        .and_then(|items| items.iter().map(|item| item.as_str().map(str::to_string)).collect());
    items.ok_or_else(|| format!("{value} is not a list of text"))
}

fn accepted(value: &Value) -> Result<Option<Pattern>, String> {
    let Some(text) = pattern_text(value)? else {
        return Ok(None);
    };
    if !is_accepted(&text, OPTION_REPETITIONS) || !crate::typescript::js_regex::is_valid(&text, "") {
        return Err(format!("dependency-cruiser refuses the pattern {text:?}"));
    }
    Ok(Some(Pattern::new(&text)))
}

/// `exclude`, `includeOnly` or `doNotFollow`: a pattern, or an object with it as `path` and nothing but `others`.
fn filter(options: &Fields, name: &str, others: &[&str]) -> Result<(Option<Pattern>, Fields), String> {
    let Some(value) = options.get(name).filter(|value| is_set(value)) else {
        return Ok((None, Fields::new()));
    };
    let Some(fields) = value.as_object() else {
        return Ok((accepted(value)?, Fields::new()));
    };
    if let Some(unknown) = fields
        .keys()
        .find(|key| *key != "path" && !others.contains(&key.as_str()))
    {
        return Err(format!("the option {name}.{unknown}"));
    }
    Ok((accepted(fields.get("path").unwrap_or(&Value::Null))?, fields.clone()))
}

fn unknown_option(options: &Fields) -> Option<String> {
    let known = |name: &str| {
        matches!(
            name,
            "exclude" | "includeOnly" | "doNotFollow" | "combinedDependencies" | "builtInModules" | "moduleSystems"
        ) || [
            "preserveSymlinks",
            "tsPreCompilationDeps",
            "enhancedResolveOptions",
            "parser",
        ]
        .contains(&name)
            || name == "externalModuleResolutionStrategy"
            || WITHOUT_EFFECT.contains(&name)
    };
    options
        .iter()
        .find(|(name, value)| !known(name) && !(UNSET.contains(&name.as_str()) && is_unset(value)))
        .map(|(name, _)| format!("the option {name}"))
}

fn unlike(options: &Fields) -> Option<&'static str> {
    let is = |name: &str, wanted: &str| options.get(name).is_none_or(|value| value.as_str() == Some(wanted));
    let systems = texts(options.get("moduleSystems")).unwrap_or_default();
    let every_system = options.get("moduleSystems").is_none() || {
        MODULE_SYSTEMS
            .iter()
            .all(|wanted| systems.iter().any(|system| system == wanted))
    };
    [
        (
            options.get("preserveSymlinks") == Some(&Value::Bool(true)),
            "preserveSymlinks other than true",
        ),
        (
            options.get("tsPreCompilationDeps").and_then(Value::as_str) == Some("specify"),
            "tsPreCompilationDeps other than \"specify\"",
        ),
        (is("parser", "acorn"), "a parser other than acorn"),
        (
            is("externalModuleResolutionStrategy", "node_modules"),
            "a resolution strategy other than node_modules",
        ),
        (every_system, "moduleSystems without one of the four"),
    ]
    .into_iter()
    .find(|(holds, _)| !holds)
    .map(|(_, reason)| reason)
}

/// `enhancedResolveOptions.extensions`, else every extension dependency-cruiser reads.
fn extensions(options: &Fields, scannable: &[String]) -> Result<Vec<String>, String> {
    let Some(resolve) = options.get("enhancedResolveOptions").filter(|value| is_set(value)) else {
        return Ok(scannable.to_vec());
    };
    let fields = resolve
        .as_object()
        .ok_or("enhancedResolveOptions that are not an object")?;
    let without_effect = |name: &str, value: &Value| {
        name == "cachedInputFileSystem" || (name == "exportsFields" && value.as_array().is_some_and(Vec::is_empty))
    };
    if let Some((unknown, _)) = fields
        .iter()
        .find(|(name, value)| *name != "extensions" && !without_effect(name, value))
    {
        return Err(format!("the option enhancedResolveOptions.{unknown}"));
    }
    match fields.get("extensions") {
        Some(listed) => texts(Some(listed)),
        None => Ok(scannable.to_vec()),
    }
}

impl Options {
    /// The options of the config with the ones of the command line, `exclude` and `includeOnly`, before them.
    pub fn read(options: &Fields, scannable: &[String]) -> Result<Options, String> {
        if let Some(unknown) = unknown_option(options) {
            return Err(unknown);
        }
        if let Some(unlike) = unlike(options) {
            return Err(unlike.to_string());
        }
        let (exclude, excluded) = filter(options, "exclude", &["dynamic"])?;
        let (include_only, _) = filter(options, "includeOnly", &[])?;
        let (do_not_follow, unfollowed) = filter(options, "doNotFollow", &["dependencyTypes"])?;
        let built_ins = options.get("builtInModules").cloned().unwrap_or_default();
        let extensions = extensions(options, scannable)?;
        Ok(Options {
            exclude: Filter {
                path: exclude,
                dynamic: excluded.get("dynamic").cloned(),
            },
            include_only,
            do_not_follow,
            unfollowed_types: texts(unfollowed.get("dependencyTypes"))?,
            combined_dependencies: options.get("combinedDependencies").is_some_and(is_set),
            built_ins: BuiltIns {
                instead: match built_ins.get("override").filter(|value| is_set(value)) {
                    Some(listed) => Some(texts(Some(listed))?),
                    None => None,
                },
                added: texts(built_ins.get("add"))?,
            },
            followable: extensions
                .iter()
                .filter(|extension| !UNFOLLOWABLE.contains(&extension.as_str()))
                .cloned()
                .collect(),
            extensions,
            skips_unused: options.get("skipAnalysisNotInRules").is_some_and(is_set),
        })
    }
}
