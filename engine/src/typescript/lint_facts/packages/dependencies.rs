//! The `package.json` around a file: what it lists, what it publishes, and the packages that
//! `no-dev-dependency-in-production` may not find in production code.
use crate::project::exceptions::sentence::Entry;
use crate::typescript::lint_facts::project::{is_true, relative};
use crate::typescript::lint_facts::{Asked, Fact};
use crate::typescript::runner::known::Known;
use crate::typescript::runner::manifest::Manifest;
use regex::Regex;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

const RULE: &str = "nitpicker/no-dev-dependency-in-production";
const DEVELOPMENT: &str = "devDependencies";
const RUNTIME: [&str; 3] = ["dependencies", "peerDependencies", "optionalDependencies"];
const PUBLISHED: [&str; 4] = ["main", "module", "exports", "bin"];
const RUN_WHERE_INSTALLED: [&str; 4] = ["start", "preinstall", "install", "postinstall"];
const BUNDLER_FILES: [&str; 2] = [".parcelrc", "angular.json"];
const SCRIPTS: &str = "scripts/";

fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("pattern")
}

static MAY_PUBLISH_SCRIPTS: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(?:\./|/)?(?:scripts(?:/|$)|[^/!][^/]*[*{\[?]|[*{\[?]|\.?$)"));
static NAMES_SCRIPTS: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?-u:\b)scripts(?-u:\b)"));
static BUNDLER_CONFIG: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(?:vite|webpack|next|rsbuild|rspack|astro|nuxt|svelte|remix|vue)\.config\."));
static BUNDLER_COMMAND: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"(?:^|[\s\u{feff};&|])(?:vite|webpack|next|rsbuild|rspack|parcel|astro|nuxt|ng|react-scripts|",
        r"vue-cli-service)(?:[\s\u{feff}]|$)"
    ))
});
static SUPPORT_FOLDER: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"(?:^|/)(?:__mocks__|__tests__|__fixtures__|test-utils|test-helpers|test-support|testing|\.storybook)/"
    ))
});
static SUPPORT_FILE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)^(?:setup-?tests?|test-?setup|(?:vitest|jest)\.setup|test-?utils)\.[cm]?[jt]sx?$"));
static STORY: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)\.(?:stories|story)\.[cm]?[jt]sx?$"));

/// A `package.json` with a section of dependencies.
pub struct Package {
    pub folder: PathBuf,
    /// `None` when the file holds no JSON object.
    pub listed: Option<Listed>,
}

pub struct Listed {
    pub development: BTreeSet<String>,
    pub runtime: BTreeSet<String>,
    /// A program that is bundled and not published: nobody installs what it lists.
    bundled: bool,
    leaves_scripts_out: bool,
}

pub type Manifests = Known<Option<Arc<Package>>>;

fn leaves_scripts_out(manifest: &Manifest) -> bool {
    let Some(json) = &manifest.json else { return false };
    let Some(files) = json.get("files").and_then(Value::as_array) else {
        return false;
    };
    let as_text = |entry: &Value| entry.as_str().map_or_else(|| entry.to_string(), String::from);
    let command = |name: &str| json.get("scripts")?.get(name)?.as_str();
    let named = |field: &str| {
        json.get(field)
            .is_some_and(|value| NAMES_SCRIPTS.is_match(&value.to_string()))
    };
    !is_true(json.get("private"))
        && !files.iter().any(|entry| MAY_PUBLISH_SCRIPTS.is_match(&as_text(entry)))
        && !PUBLISHED.into_iter().chain(["directories"]).any(named)
        && !RUN_WHERE_INSTALLED
            .into_iter()
            .filter_map(command)
            .any(|command| command.contains(SCRIPTS))
}

fn is_bundled(manifest: &Manifest) -> bool {
    if PUBLISHED.iter().any(|field| manifest.has(field)) {
        return false;
    }
    let build = manifest
        .json
        .as_ref()
        .and_then(|json| json.get("scripts")?.get("build")?.as_str());
    build.is_some_and(|build| BUNDLER_COMMAND.is_match(build)) || {
        let entries = std::fs::read_dir(&manifest.folder).into_iter().flatten().flatten();
        entries
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .any(|name| BUNDLER_CONFIG.is_match(&name) || BUNDLER_FILES.contains(&name.as_str()))
    }
}

/// The package a folder's own `package.json` describes; `None` for one that lists no dependencies.
fn package_in(folder: &Path) -> Option<Arc<Package>> {
    let manifest = Manifest::read(folder)?;
    let names = |section: &str| -> BTreeSet<String> { manifest.names(section).map(String::from).collect() };
    if manifest.json.is_some() && !RUNTIME.iter().any(|section| manifest.has(section)) && !manifest.has(DEVELOPMENT) {
        return None;
    }
    let listed = manifest.json.is_some().then(|| Listed {
        development: names(DEVELOPMENT),
        runtime: RUNTIME.into_iter().flat_map(names).collect(),
        bundled: is_bundled(&manifest),
        leaves_scripts_out: leaves_scripts_out(&manifest),
    });
    let folder = folder.to_path_buf();
    Some(Arc::new(Package { folder, listed }))
}

/// The package of a folder: the nearest `package.json` that lists dependencies or cannot be read.
pub fn nearest(manifests: &Manifests, folder: &Path) -> Option<Arc<Package>> {
    let known = |folder: &Path| manifests.of(&folder.to_string_lossy(), || package_in(folder));
    folder.ancestors().find_map(known)
}

fn is_support_file(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    SUPPORT_FOLDER.is_match(file) || SUPPORT_FILE.is_match(name) || STORY.is_match(name)
}

pub fn facts(asked: &Asked) -> Result<Vec<Fact>, String> {
    let project = asked.project;
    let file = project.below_root(asked.file);
    let folder = Path::new(asked.file).parent().unwrap_or(Path::new("/"));
    let Some(package) = nearest(&project.manifests, folder).filter(|_| !is_support_file(&file)) else {
        return Ok(Vec::new());
    };
    let Some(listed) = &package.listed else {
        let manifest = package.folder.join("package.json");
        return Ok(vec![("unreadable", project.below_root(&manifest.to_string_lossy()))]);
    };
    let is_script = || relative(&package.folder, asked.file).starts_with(SCRIPTS);
    if listed.bundled || (listed.leaves_scripts_out && is_script()) {
        return Ok(Vec::new());
    }
    let only: Vec<&String> = listed.development.difference(&listed.runtime).collect();
    let hint = Entry {
        rule: RULE,
        path: &file,
        ..Entry::default()
    };
    Ok(vec![
        ("dev-only", serde_json::to_string(&only).expect("json")),
        ("hint", hint.sentence()),
    ])
}
