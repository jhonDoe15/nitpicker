//! What a cruise is asked for: the files, the config, and what only Node can tell of the project's tsconfig.
use super::config::options::Options;
use super::config::patterns::Patterns;
use super::config::rules::RuleSet;
use super::walk::types::Aliases;
use crate::typescript::imports::Transpile;
use crate::typescript::imports::resolve::Mapping;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

/// Characters that may make a pattern a glob, which dependency-cruiser expands itself.
const GLOB: [char; 10] = ['*', '?', '[', ']', '{', '}', '(', ')', '!', '\\'];

/// A cruise as Node writes it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Written {
    base_directory: PathBuf,
    patterns: Vec<String>,
    /// `exclude` and `includeOnly` of the command line, which take the place of the config's own.
    #[serde(default)]
    exclude: Option<String>,
    #[serde(default)]
    include_only: Option<String>,
    config: Map<String, Value>,
    /// The extensions dependency-cruiser reads with the compilers it finds, in its order.
    scannable: Vec<String>,
    builtin_modules: HashSet<String>,
    /// How the compiler options write a file as JavaScript, `None` for options the engine does not follow.
    transpile: Option<String>,
    /// The path mapping of tsconfig-paths, `None` when the tsconfig does not load there.
    mapping: Option<Vec<Mapping>>,
    #[serde(default)]
    base_url: Option<String>,
    #[serde(default)]
    paths: Vec<String>,
    /// The file with the checks whose reports are wanted in the place of the graph.
    #[serde(default)]
    checks: Option<PathBuf>,
}

pub struct Request {
    pub base: PathBuf,
    pub patterns: Vec<String>,
    pub scannable: Vec<String>,
    pub builtin_modules: HashSet<String>,
    pub transpile: Option<Transpile>,
    pub mapping: Option<Vec<Mapping>>,
    pub aliases: Aliases,
}

pub struct Cruise {
    pub request: Request,
    pub options: Options,
    pub rules: RuleSet,
    pub patterns: Patterns,
    pub checks: Option<PathBuf>,
}

/// `path.normalize` without a slash at the end, for a path below or beside the base directory.
fn normalized(pattern: &str) -> Result<String, String> {
    if pattern.is_empty() || pattern.starts_with('/') || pattern.contains(GLOB) {
        return Err(format!("the pattern {pattern:?} is not a plain relative path"));
    }
    let mut parts: Vec<Component> = Vec::new();
    for part in Path::new(pattern).components() {
        match (part, parts.last()) {
            (Component::CurDir, _) => {}
            (Component::ParentDir, Some(Component::Normal(_))) => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    let path: PathBuf = parts.into_iter().collect();
    let path = path.to_str().filter(|path| !path.is_empty()).unwrap_or(".");
    Ok(path.replace(std::path::MAIN_SEPARATOR, "/"))
}

fn object(value: Option<&Value>, name: &str) -> Result<Map<String, Value>, String> {
    match value {
        None | Some(Value::Null) => Ok(Map::new()),
        Some(Value::Object(fields)) => Ok(fields.clone()),
        Some(_) => Err(format!("{name} that are not an object")),
    }
}

impl Cruise {
    /// Reads the request. The inner error says what the engine does not follow, the outer one that it is no request.
    pub fn read(text: &str) -> Result<Result<Cruise, String>, String> {
        let written: Written = serde_json::from_str(text).map_err(|error| error.to_string())?;
        Ok(Cruise::new(written))
    }

    fn new(written: Written) -> Result<Cruise, String> {
        let mut options = object(written.config.get("options"), "options")?;
        for (name, value) in [("exclude", written.exclude), ("includeOnly", written.include_only)] {
            if let Some(value) = value {
                options.insert(name.to_string(), Value::String(value));
            }
        }
        Ok(Cruise {
            options: Options::read(&options, &written.scannable)?,
            rules: RuleSet::read(&written.config)?,
            patterns: Patterns::default(),
            checks: written.checks,
            request: Request {
                base: written.base_directory,
                patterns: written
                    .patterns
                    .iter()
                    .map(|pattern| normalized(pattern))
                    .collect::<Result<_, _>>()?,
                scannable: written.scannable,
                builtin_modules: written.builtin_modules,
                transpile: written.transpile.as_deref().map(Transpile::parse).transpose()?,
                mapping: written.mapping,
                aliases: Aliases {
                    base_url: written.base_url,
                    paths: written.paths,
                },
            },
        })
    }

    pub fn base(&self) -> &Path {
        &self.request.base
    }
}

#[cfg(test)]
mod tests {
    use super::{Cruise, normalized};

    #[test]
    fn a_pattern_is_a_plain_path() {
        for (pattern, wanted) in [
            ("./src/", "src"),
            (".", "."),
            ("a/../b", "b"),
            ("src/test", "src/test"),
            ("../a", "../a"),
            ("./", "."),
        ] {
            assert_eq!(normalized(pattern).as_deref(), Ok(wanted), "{pattern}");
        }
        for pattern in ["src/*.ts", "/src", "", "{a,b}"] {
            assert!(normalized(pattern).is_err(), "{pattern}");
        }
    }

    fn read(options: &str) -> Result<Cruise, String> {
        let request = format!(
            "{{\"baseDirectory\":\"/p\",\"patterns\":[\"src\"],\"exclude\":\"^out/\",\
             \"config\":{{\"options\":{options}}},\
             \"scannable\":[\".ts\"],\"builtinModules\":[],\"transpile\":\"\",\"mapping\":null}}"
        );
        Cruise::read(&request).expect("a request")
    }

    #[test]
    fn the_command_line_wins_over_the_config() {
        let own = "\"preserveSymlinks\":true,\"tsPreCompilationDeps\":\"specify\"";
        let cruise = read(&format!("{{{own},\"exclude\":\"^src/\"}}")).unwrap_or_else(|reason| panic!("{reason}"));
        assert_eq!(cruise.options.exclude.matches("out/a.ts"), Ok(true));
        assert_eq!(cruise.options.exclude.matches("src/a.ts"), Ok(false));
        let uncovered = read(&format!("{{{own},\"focus\":\"^src/\"}}")).err();
        assert_eq!(uncovered.as_deref(), Some("the option focus"));
        assert!(Cruise::read("{}").is_err());
    }
}
