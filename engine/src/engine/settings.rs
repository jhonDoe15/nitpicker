//! Run settings: what changes the findings of a run comes in as a flag (or a key of a `--run` file), and debug and
//! tracing switches as `--debug <name>[=<value>],...`. The environment variables that used to carry them are still
//! read for one release, with a line on stderr when one is used.
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;

pub struct Setting {
    pub flag: &'static str,
    /// The environment variable read when the flag is not given.
    pub legacy: &'static str,
    /// `None` for a switch, else what the value is, for `--help`.
    pub value: Option<&'static str>,
    pub help: &'static str,
}

const fn setting(flag: &'static str, legacy: &'static str, value: Option<&'static str>, help: &'static str) -> Setting {
    Setting { flag, legacy, value, help }
}

pub const SETTINGS: &[Setting] = &[
    setting("--format", "", Some("json|sarif|legacy"), "how java and typescript-lint write findings: the report (json), SARIF 2.1.0, or the output before schemaVersion 1 (legacy, kept for one release)"),
    setting("--xpath-rules", "NP_XPATH_RULES", Some("<file>"), "the PMD XPath rules a Java run may run (JSON, see README)"),
    setting("--errorprone-only", "NP_EP_ONLY", Some("<a,b>"), "the Error Prone checks `_ErrorProne` runs (empty: none); --rules can name them too"),
    setting("--spotbugs-only", "NP_SB_ONLY", Some("<a,b>"), "the SpotBugs patterns `_SpotBugs` reports (empty: none); --rules can name them too"),
    setting("--xpath-only", "NP_XPATH_ONLY", Some("<a,b>"), "the rules of --xpath-rules that `_XPath` runs; --rules can name them too"),
    setting("--suppress-marker", "NP_SUPPRESS_MARKER", Some("<text>"), "the comment that suppresses findings on its line (default NOPMD)"),
    setting("--jdk", "NITPICKER_JDK", Some("<folder>"), "the JDK whose classes Java types come from (default JAVA_HOME)"),
    setting("--slow-files", "", Some("<ms>"), "name on stderr each pass over a file that took longer"),
    setting("--nullaway-packages", "NP_NULLAWAY_PACKAGES", Some("<a,b>"), "NullAway's annotated packages"),
    setting("--synthetic-parameter-names", "", None, "name class-file parameters arg0, arg1, ... as javac does without -parameters or annotation processors"),
    setting("--checkreturnvalue-packages", "", Some("<a,b>"), "CheckReturnValue's Packages (default: the packages of the sources)"),
    setting("--errorprone-may-report", "NP_EP_MAY_REPORT", Some("<a,b>"), "Error Prone checks to ask, per file, whether they may report there"),
    setting("--errorprone-quiet-generated", "NP_EP_QUIET_GENERATED", Some("<a,b>"), "-XepDisableWarningsInGeneratedCode; the checks at error level"),
    setting("--errorprone-context-roots", "NP_EP_CONTEXT_ROOTS", Some("<paths>"), "source folders Error Prone reads but does not check (generated code)"),
    setting("--errorprone-audit-classes", "NP_EP_AUDIT_CLASSES", Some("<paths>"), "class folders to compare with the sources for code annotation processors rewrote"),
    setting("--spotbugs-context-roots", "NP_SB_CONTEXT_ROOTS", Some("<paths>"), "source folders SpotBugs reads as aux classes but does not check"),
    setting("--spotbugs-audit-classes", "NP_SB_AUDIT_CLASSES", Some("<paths>"), "as --errorprone-audit-classes, for SpotBugs"),
    setting("--spotbugs-low-priority", "NP_SB_LOW", None, "report SpotBugs patterns at low priority too"),
    setting("--spotbugs-exact", "", None, "report what SpotBugs reports, without the engine's false-positive hardening (parity checks)"),
    setting("--main-roots", "", Some("<paths>"), "the main source folders: ThreadLocalNeverRemoved reads only the files under them (default: every file), and BypassedCollaborator, HttpClientWithoutBootBuilder, SelfBuiltClient, HandBuiltBean, SpringSecurityShadowedMatcher, ConfigurationPropertiesNotValidated, NestedConstraintsNotCascaded, ServiceConstraintsNotValidated and ValidationProviderMissing too (default: every file outside a test source folder), and ReflectionOnPrivateMemberInTest, UnawaitedAsyncVerificationInTest and LiveScheduledJobInTest report only the others"),
    setting("--main-classpath", "", Some("<paths>"), "the compile and runtime class path of the main sources, for ValidationProviderMissing (default: unknown, and the rule reports nothing)"),
    setting("--deeply-nested-max-depth", "NP_DEEPLY_NESTED_MAX_DEPTH", Some("<n>"), "Error Prone DeeplyNested's maxDepth"),
];

pub struct Debug {
    pub name: &'static str,
    pub legacy: &'static str,
    pub help: &'static str,
}

const fn debug(name: &'static str, legacy: &'static str, help: &'static str) -> Debug {
    Debug { name, legacy, help }
}

pub const DEBUG: &[Debug] = &[
    debug("trace", "NITPICKER_ENGINE_TRACE", ": timings of the TypeScript passes and the compiler session"),
    debug("xpath-stats", "NP_XPATH_STATS", "=<file>: time and findings per XPath rule"),
    debug("xpath-vouched-out", "NP_XPATH_VOUCHED_OUT", "=<file>: the vouched names the XPath rules used"),
    debug("slow-xpath", "NP_SLOW", "=<ms>: the files the XPath rules took longer on"),
    debug("custom-stats", "NP_CUSTOM_STATS", "=<file>: time and findings per custom rule"),
    debug("resolver", "NP_DBG", "[=<File.java:line,...>]: the type questions the resolver gave up on"),
    debug("steps", "NP_TRACE", "=<File.java:line,...>: NullAway's step values on those lines"),
    debug("tree-out", "NP_TREE_OUT", "=<file>: PMD's tree of each file (_PmdTree)"),
    debug("tree-sexp", "NP_SEXP", ": tree-out as tree-sitter's S-expression"),
    debug("tree-types", "NP_TYPES", ": tree-out with the resolved types"),
    debug("cpd-tokens", "NP_CPD_TOKENS", "=<file>: CPD's tokens"),
    debug("errorprone-profile", "NP_EP_PROFILE", ": time per Error Prone check"),
    debug("nullness", "NP_EP_NULLNESS", "=<file>: the nullness dataflow's values"),
    debug("nullness-lost", "NP_LOST", ": where the nullness dataflow loses a value"),
    debug("javac-lint", "", ": where _JavacLint leaves a file to javac, and why"),
    debug("javac-tree-out", "NP_JAVAC_TREE_OUT", "=<folder>: javac's tree as DeeplyNested sees it"),
    debug("spotbugs-calls", "NP_SB_CALLS", "=<file>: the call edges SpotBugs' summaries use"),
    debug("test-panic", "NITPICKER_ENGINE_TEST_PANIC", "=<text>: panic on every file whose path holds the text (tests)"),
    debug("estree-view", "", "=json|compare: build the ESTree view from oxc's JSON text as before, or both and name differences"),
    debug("effects-sizes", "", "effects also writes how the size of each looped collection was answered"),
    debug("effects-stats", "", "=<file>: classes and summaries an effects run holds after each module"),
    debug("effects-starts", "", "[=all]: rows for the work each call leaves running, under _LeftoverWork, and for work on a sized pool, under _BoundedStart; all: with the work waited for"),
    debug("effects-view", "", "=consumer: effects analyses each module of a build on its own, as the removed Java pass did"),
    debug("module-view", "", "=separate: java-module runs each family as its own call would, one after another, for comparing"),
    debug("typed-idle-release", "", "=<ms>: the typed server lets go of its last project after this long without a call (default 2000, 0: never)"),
    debug("build-index", "", "=<file>: session writes every answer of the build index at finish"),
    debug("build-stats", "", "=<file>: session writes one JSON line per unit: memory, families' times, units in flight, store totals"),
];

/// The switches that change what the process reports about itself, not what a request writes.
const OWN: &[&str] = &["build-stats", "build-index"];

#[derive(Default)]
struct Store {
    given: HashMap<&'static str, Vec<String>>,
    debug: HashMap<&'static str, String>,
}

static STORE: OnceLock<Store> = OnceLock::new();

fn store() -> &'static Store {
    STORE.get_or_init(|| from_legacy(Store::default()))
}

/// The variables of the settings and switches no flag gave; each one used gets a line on stderr.
fn from_legacy(mut store: Store) -> Store {
    for setting in SETTINGS.iter().filter(|setting| !setting.legacy.is_empty()) {
        if store.given.contains_key(setting.flag) {
            continue;
        }
        if let Ok(value) = std::env::var(setting.legacy) {
            eprintln!("nitpicker-engine: {} is deprecated; use {}", setting.legacy, setting.flag);
            store.given.insert(setting.flag, vec![value]);
        }
    }
    for switch in DEBUG {
        if store.debug.contains_key(switch.name) {
            continue;
        }
        if let Ok(value) = std::env::var(switch.legacy) {
            eprintln!("nitpicker-engine: {} is deprecated; use --debug {}", switch.legacy, switch.name);
            store.debug.insert(switch.name, value);
        }
    }
    store
}

/// Takes the settings, `--debug` and the keys of `--run` files out of a command's arguments and keeps them for the
/// run; returns the rest. Call once, before anything reads a setting.
pub fn take(command: &str, args: Vec<String>) -> Result<Vec<String>, String> {
    let args = super::run_file::expanded(args)?;
    let mut store = Store::default();
    let mut rest = Vec::with_capacity(args.len());
    let mut items = args.into_iter();
    while let Some(arg) = items.next() {
        if arg == "--debug" {
            let listed = items.next().ok_or_else(|| format!("{command}: --debug needs a value"))?;
            for (name, value) in switches(&listed)? {
                store.debug.insert(name, value);
            }
        } else if let Some(setting) = SETTINGS.iter().find(|setting| setting.flag == arg) {
            let value = match setting.value {
                None => String::new(),
                Some(_) => items.next().ok_or_else(|| format!("{command}: {arg} needs a value"))?,
            };
            store.given.entry(setting.flag).or_default().push(value);
        } else {
            rest.push(arg);
        }
    }
    STORE.set(from_legacy(store)).map_err(|_| "the settings were read before they were set".to_string())?;
    Ok(rest)
}

/// Everything that decides what a request writes besides the request itself: the settings and the debug switches,
/// the working folder relative paths resolve in, and `JAVA_HOME`. A session serves only callers whose fingerprint is
/// its own.
pub fn fingerprint() -> String {
    let store = store();
    let mut given: Vec<(&str, &Vec<String>)> = store.given.iter().map(|(flag, values)| (*flag, values)).collect();
    given.sort();
    let mut debug: Vec<(&str, &String)> = store.debug.iter().filter(|(name, _)| !OWN.contains(name)).map(|(name, value)| (*name, value)).collect();
    debug.sort();
    let folder = std::env::current_dir().map(|folder| folder.display().to_string()).unwrap_or_default();
    serde_json::json!({ "settings": given, "debug": debug, "folder": folder, "javaHome": std::env::var("JAVA_HOME").ok() }).to_string()
}

/// `name[=value],...`; a part that names no switch belongs to the value before it (`steps=A.java:3,B.java:4`).
fn switches(listed: &str) -> Result<Vec<(&'static str, String)>, String> {
    let mut found: Vec<(&'static str, String)> = Vec::new();
    for part in listed.split(',') {
        let (name, value) = part.split_once('=').unwrap_or((part, ""));
        match DEBUG.iter().find(|switch| switch.name == name) {
            Some(switch) => found.push((switch.name, value.to_string())),
            None => match found.last_mut() {
                Some((_, earlier)) if !earlier.is_empty() => {
                    earlier.push(',');
                    earlier.push_str(part);
                }
                _ => return Err(format!("unknown --debug switch {name}; known: {}", DEBUG.iter().map(|switch| switch.name).collect::<Vec<_>>().join(", "))),
            },
        }
    }
    Ok(found)
}

/// Every value of a setting, as given; for the flags of a request, which are read from the request.
pub(crate) fn given(flag: &str) -> Option<&'static Vec<String>> {
    store().given.get(flag)
}

fn build_wide(flag: &str) -> Option<&'static Vec<String>> {
    assert!(!super::request::PER_REQUEST.contains(&flag), "{flag} is a setting of the request: read it from Options::request");
    given(flag)
}

/// The value of a setting given last, `""` for a switch that is on.
pub fn text(flag: &str) -> Option<&'static str> {
    build_wide(flag).and_then(|values| values.last()).map(String::as_str)
}

pub fn on(flag: &str) -> bool {
    text(flag).is_some()
}

/// The comma-separated names of a setting, every time it was given.
pub fn names(flag: &str) -> Option<Vec<String>> {
    split_names(build_wide(flag)?)
}

pub(super) fn split_names(values: &[String]) -> Option<Vec<String>> {
    Some(values.iter().flat_map(|value| value.split(',')).map(str::trim).filter(|name| !name.is_empty()).map(String::from).collect())
}

/// The paths of a setting, split like a class path, every time it was given.
pub fn paths(flag: &str) -> Vec<PathBuf> {
    build_wide(flag).map(|values| split_paths(values)).unwrap_or_default()
}

pub(super) fn split_paths(values: &[String]) -> Vec<PathBuf> {
    values.iter().flat_map(std::env::split_paths).filter(|path| !path.as_os_str().is_empty()).collect()
}

/// The value of a debug switch, `""` when it is on without one.
pub fn debug_value(name: &str) -> Option<&'static str> {
    debug_assert!(DEBUG.iter().any(|switch| switch.name == name), "unknown debug switch {name}");
    store().debug.get(name).map(String::as_str)
}

pub fn debugging(name: &str) -> bool {
    debug_value(name).is_some()
}

#[cfg(test)]
mod tests {
    use super::switches;

    #[test]
    fn debug_values_keep_their_commas() {
        let found = switches("steps=A.java:3,B.java:4,errorprone-profile").expect("known");
        assert_eq!(found, vec![("steps", "A.java:3,B.java:4".to_string()), ("errorprone-profile", String::new())]);
        assert!(switches("nope").is_err());
        assert!(switches("trace,nope").is_err());
    }
}
