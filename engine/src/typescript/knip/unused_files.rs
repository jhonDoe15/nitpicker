//! knip's unused files (the `files` issues) of one workspace, answered without a knip run: the entry patterns and
//! project patterns knip builds in `build` (`graph/build.ts`) from the knip config, the manifest and the plugin
//! inputs, the merged globber, and a walk over the import graph with the engine's module resolution. knip is ISC
//! licensed. Whatever this port cannot answer as knip does, such as production mode, compilers or a plugin that is
//! not fully read, is handed back (`handBack`) so the caller keeps knip for that workspace.
use super::enable::{is_file, truthy};
use super::files::{Globber, paths};
use super::follow::handle;
use super::inputs::override_of;
use super::picomatch::{Options, Set as GlobSet};
use super::scripts::text_join;
use super::table::{FUNCTION, plugins as table};
use crate::typescript::resolve::{Modules, take_unread};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

/// The reasons a workspace goes back to knip.
pub(super) type Hand = Vec<String>;

pub(super) fn hand<T>(reason: impl Into<String>) -> Result<T, Hand> {
    Err(vec![reason.into()])
}

/// knip's `DEFAULT_EXTENSIONS` (`constants.ts`), without the dot.
const EXTENSIONS: [&str; 8] = ["js", "mjs", "cjs", "jsx", "ts", "tsx", "mts", "cts"];

/// The plugins whose `registerCompilers` may add file extensions (`WorkspaceWorker.registerCompilers`).
const COMPILER_PLUGINS: &[&str] = &[
    "astro",
    "fumadocs",
    "marko",
    "nuxt",
    "prisma",
    "qwik",
    "stencil",
    "storybook",
    "svelte",
    "tailwind",
    "unplugin-auto-import",
    "unplugin-vue-components",
    "unplugin-vue-markdown",
    "vue",
];

/// The plugins whose `registerVisitors` add imports, scripts or registered exports while knip reads a file
/// (`WorkspaceWorker.registerVisitors`); the glob visitors of vite, webpack and rspack are caught in the walk.
const VISITOR_PLUGINS: &[&str] = &["catalyst", "execa", "fast", "knex", "lit", "nano-spawn", "pino", "zx"];

/// The dependencies that switch on a built-in compiler of knip (`compilers/index.ts`), which adds file extensions.
const COMPILER_DEPENDENCIES: &[&str] = &[
    "@mdx-js/esbuild",
    "@mdx-js/loader",
    "@mdx-js/mdx",
    "@mdx-js/node-loader",
    "@mdx-js/preact",
    "@mdx-js/react",
    "@mdx-js/rollup",
    "@mdx-js/vue",
    "remark-mdx",
    "sass",
    "sass-embedded",
    "node-sass",
    "less",
    "stylus",
    "@tsrx/core",
    "@tsrx/react",
    "@tsrx/preact",
    "@tsrx/vue",
    "@tsrx/solid",
    "@tsrx/ripple",
];

/// `typescript-knip-unused-files --dir <workspace> [--config <knip config JSON file>] [--production]`: one JSON object,
/// `{"files": [...], "handBack": null}` with the workspace-relative paths of knip's unused files, or `{"handBack":
/// [reasons]}` when knip has to answer.
pub fn run(args: &[String]) {
    let mut arguments = crate::cli::Args::new("typescript-knip-unused-files", args);
    let mut dir = None;
    let mut config = Value::Object(Default::default());
    let mut production = false;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--dir" => dir = Some(arguments.value("--dir")),
            "--config" => {
                let file = arguments.value("--config");
                config = serde_json::from_str(&crate::cli::args::read(&file)).unwrap_or_else(|problem| {
                    crate::cli::fail(&format!("typescript-knip-unused-files: {file} is not JSON: {problem}"))
                });
            }
            "--production" => production = true,
            other => arguments.unknown(other),
        }
    }
    let dir = arguments.required(dir, "--dir");
    println!("{}", unused_files(Path::new(&dir), &config, production));
}

/// The `files` issues of knip for the workspace `dir` (knip's only workspace) with the knip `config`, or the reasons
/// it cannot say.
pub fn unused_files(dir: &Path, config: &Value, production: bool) -> Value {
    match find(dir, config, production) {
        Ok(files) => json!({ "files": files, "handBack": null }),
        Err(reasons) => json!({ "handBack": reasons }),
    }
}

fn find(dir: &Path, config: &Value, production: bool) -> Result<Vec<String>, Hand> {
    let analysed = analysed(dir, config, production)?;
    let hidden = ignore_matchers(&analysed.cwd, config, &["ignore", "ignoreFiles"])?;
    let mut unused = Vec::new();
    for file in analysed.project.iter().filter(|file| !analysed.reached.contains(Path::new(file.as_str()))) {
        if !is_ignored(&hidden, file)? {
            unused.push(paths::relative(&analysed.cwd, file));
        }
    }
    Ok(unused)
}

/// What knip's `build` and `walkAndAnalyze` know about the workspace before the issues are collected, shared by the
/// unused files, the unused exports and the dependencies: absolute paths, the entry files with those that skip the
/// exports analysis (`skipExportsAnalysis`), the project files, the files the walk reached and what
/// `workspace_plugins` answered.
pub(super) struct Analysed {
    pub cwd: String,
    pub entries: BTreeSet<String>,
    pub skip_exports: BTreeSet<String>,
    pub project: BTreeSet<String>,
    pub reached: HashSet<PathBuf>,
    pub globber: Globber,
    pub plugins: Value,
}

pub(super) fn analysed(dir: &Path, config: &Value, production: bool) -> Result<Analysed, Hand> {
    if production {
        return hand("production");
    }
    let plugins = super::workspace_plugins(dir, config, production);
    incomplete(&plugins)?;
    let manifest = manifest_of(dir);
    unsupported(dir, config, &manifest, &plugins)?;
    let Ok(real) = std::fs::canonicalize(dir) else { return hand("workspace folder") };
    let cwd = real.to_string_lossy().into_owned();
    let Some(globber) = Globber::new(&cwd) else { return hand("gitignore") };
    let tree = Tree { cwd, globber };
    let sorted = sort_inputs(&tree, &manifest, plugins["inputs"].as_array().map_or(&[][..], Vec::as_slice))?;
    let enabled = names(&plugins["enabled"]);
    let (plugin_configs, plugin_project) = plugin_patterns(config, &enabled)?;
    let entries = entry_files(&tree, config, &manifest, &sorted, plugin_configs)?;
    let mut skip_exports: BTreeSet<String> = sorted.files.iter().cloned().collect();
    for patterns in sorted.skipped.values() {
        skip_exports.extend(tree.glob(patterns, true)?.into_iter().filter(|file| accepted(file)));
    }
    let mut project = entries.clone();
    let patterns = project_patterns(config, &sorted, plugin_project);
    project.extend(tree.glob(&patterns, true)?.into_iter().filter(|file| accepted(file)));
    declarations(&tree, dir, &project)?;
    let reached = walk(&entries)?;
    Ok(Analysed { cwd: tree.cwd, entries, skip_exports, project, reached, globber: tree.globber, plugins })
}

/// The workspace folder as the globs see it, and its gitignore files.
struct Tree {
    cwd: String,
    globber: Globber,
}

impl Tree {
    /// knip's `_glob` for the workspace: absolute paths, sorted.
    fn glob(&self, patterns: &[String], gitignore: bool) -> Result<Vec<String>, Hand> {
        self.globber.glob(&self.cwd, patterns, gitignore).ok_or_else(|| vec!["glob".to_string()])
    }
}

fn manifest_of(dir: &Path) -> Value {
    let text = std::fs::read_to_string(dir.join("package.json")).unwrap_or_default();
    serde_json::from_str(&text).ok().filter(Value::is_object).unwrap_or(json!({}))
}

fn names(value: &Value) -> Vec<String> {
    value.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}

/// Whether `workspace_plugins` answered completely: its workspace-wide `pending` and that of every plugin.
fn incomplete(plugins: &Value) -> Result<(), Hand> {
    let mut pending = names(&plugins["pending"]);
    for plugin in plugins["plugins"].as_array().into_iter().flatten() {
        let name = plugin["name"].as_str().unwrap_or_default();
        pending.extend(names(&plugin["pending"]).into_iter().map(|reason| format!("{name}: {reason}")));
    }
    if pending.is_empty() { Ok(()) } else { Err(pending) }
}

/// What changes knip's project files or entry files in a way this port does not follow: knip config keys, the knip
/// config file itself (an entry), compilers (more extensions) and a tsconfig that may map output to source folders
/// (`augmentWorkspace` in `util/to-source-path.ts`).
fn unsupported(dir: &Path, config: &Value, manifest: &Value, plugins: &Value) -> Result<(), Hand> {
    for key in ["compilers", "asyncCompilers", "paths"] {
        if config.get(key).is_some() {
            return hand(format!("config {key}"));
        }
    }
    if config.get("ignoreIssues").and_then(Value::as_object).is_some_and(|issues| !issues.is_empty()) {
        return hand("config ignoreIssues");
    }
    let code_configs = ["knip.ts", "knip.js", "knip.config.ts", "knip.config.js"];
    if let Some(file) = code_configs.iter().find(|file| is_file(dir, file)) {
        return hand(format!("knip config file {file}"));
    }
    if let Some(name) = names(&plugins["enabled"]).iter().find(|name| COMPILER_PLUGINS.contains(&name.as_str())) {
        return hand(format!("compilers of {name}"));
    }
    if let Some(name) = names(&plugins["enabled"]).iter().find(|name| VISITOR_PLUGINS.contains(&name.as_str())) {
        return hand(format!("visitors of {name}"));
    }
    if let Some(name) = dependency_names(manifest).find(|name| COMPILER_DEPENDENCIES.contains(&name.as_str())) {
        return hand(format!("compiler for {name}"));
    }
    let tsconfig = dir.join("tsconfig.json");
    if tsconfig.exists() {
        let text = std::fs::read_to_string(&tsconfig).unwrap_or_default();
        if text.is_empty() || text.contains("outDir") || text.contains("extends") {
            return hand("tsconfig that may map output folders to sources");
        }
    }
    Ok(())
}

fn dependency_names(manifest: &Value) -> impl Iterator<Item = String> + '_ {
    ["dependencies", "devDependencies", "peerDependencies", "optionalDependencies"]
        .into_iter()
        .filter_map(|field| manifest.get(field).and_then(Value::as_object))
        .flat_map(|map| map.keys().cloned())
}

/// The patterns `build` sorts the plugin inputs into, by plugin group: entries that keep their exports analysed
/// (`allowIncludeExports`) and those that skip it are globbed apart, as knip globs them.
#[derive(Default)]
struct Sorted {
    plain: BTreeMap<String, Vec<String>>,
    skipped: BTreeMap<String, Vec<String>>,
    production_skipped: Vec<String>,
    project: Vec<String>,
    files: Vec<String>,
}

impl Sorted {
    fn add_entry(&mut self, input: &Value, pattern: String) {
        let group = input["group"].as_str().unwrap_or_default().to_string();
        if input["allowIncludeExports"] == true {
            self.plain.entry(group).or_default().push(pattern);
            return;
        }
        if input["production"] == true && group.is_empty() {
            self.production_skipped.push(pattern.clone());
        }
        self.skipped.entry(group).or_default().push(pattern);
    }
}

/// The loop over the plugin inputs in `build` (`graph/build.ts`): `entry` inputs become entry patterns, `project`
/// inputs project patterns, the inputs `handleInput` resolves to a file become entry files, and the rest (binaries,
/// config files, ignores, catalogs) add no file. Any other kind goes back to knip.
fn sort_inputs(tree: &Tree, manifest: &Value, inputs: &[Value]) -> Result<Sorted, Hand> {
    let mut sorted = Sorted::default();
    for input in inputs {
        let kind = input["type"].as_str().unwrap_or_default();
        let specifier = input["specifier"].as_str().unwrap_or_default();
        match kind {
            "entry" => sorted.add_entry(input, workspace_relative(&tree.cwd, specifier)),
            "project" => sorted.project.push(workspace_relative(&tree.cwd, specifier)),
            "binary" | "config" | "ignore" | "catalog" => {}
            "dependency" | "deferResolve" | "deferResolveEntry" => {
                sorted.files.extend(resolved_entry(tree, manifest, input)?);
            }
            other => return hand(format!("input {other}")),
        }
    }
    Ok(sorted)
}

/// `toWorkspaceRelative` of `build`.
fn workspace_relative(cwd: &str, specifier: &str) -> String {
    if specifier.starts_with('/') { paths::relative(cwd, specifier) } else { specifier.to_string() }
}

/// `handleInput` (`util/create-input-handler.ts`) for an input that is no pattern: the file it resolves to, which
/// `build` adds as an entry file. A package name that resolves to a file outside `node_modules`, a name the manifest
/// does not list, an alias or a relative `dir` are left to knip.
fn resolved_entry(tree: &Tree, manifest: &Value, input: &Value) -> Result<Option<String>, Hand> {
    let Some(containing) = input["containingFile"].as_str() else { return Ok(None) };
    let kind = input["type"].as_str().unwrap_or_default();
    let specifier = input["specifier"].as_str().unwrap_or_default();
    if matches!(specifier, "node" | "bun" | "deno") {
        return Ok(None);
    }
    let containing = text_join(&tree.cwd, containing);
    let package = handle::package_name(specifier);
    if package.is_some() && manifest.get("name").and_then(Value::as_str) == package {
        return hand("input names the workspace itself");
    }
    match (kind, package) {
        ("dependency", Some(_)) => {
            let outside = handle::resolve(specifier, &containing).is_some_and(|file| !file.contains("node_modules"));
            return if outside { hand("dependency that resolves outside node_modules") } else { Ok(None) };
        }
        ("dependency", None) => return hand("dependency that is no package name"),
        ("deferResolve", Some(name)) => {
            return if handle::is_listed(manifest, name) { Ok(None) } else { hand("deferResolve of an unlisted name") };
        }
        ("deferResolveEntry", Some(_)) if specifier.contains("node_modules") => {
            return hand("deferResolveEntry in node_modules");
        }
        _ => {}
    }
    file_entry(tree, input, specifier, &containing)
}

/// The end of `handleInput`: `specifier` joined to the input's `dir` (or the folder of the file that names it) and
/// resolved as a file; a file outside `node_modules` that is not gitignored is the entry.
fn file_entry(tree: &Tree, input: &Value, specifier: &str, containing: &str) -> Result<Option<String>, Hand> {
    if specifier.starts_with(['#', '~', '@']) {
        return hand("input through an alias");
    }
    let dir = match input.get("dir") {
        None => None,
        Some(Value::String(dir)) if dir.starts_with('/') => Some(dir.as_str()),
        Some(_) => return hand("input with a relative dir"),
    };
    let base_dir = dir.map_or_else(|| dirname(containing), str::to_string);
    let file_path = if specifier.starts_with('/') { specifier.to_string() } else { text_join(&base_dir, specifier) };
    let base_path = dir.map_or_else(|| containing.to_string(), |dir| text_join(dir, "file.ts"));
    let Some(found) = handle::resolve(&file_path, &base_path).filter(|found| !found.contains("node_modules")) else {
        return Ok(None);
    };
    match tree.globber.is_ignored(&found) {
        Some(false) => Ok(Some(found)),
        Some(true) => Ok(None),
        None => hand("gitignore"),
    }
}

fn dirname(path: &str) -> String {
    match path.rfind('/') {
        Some(0) => "/".to_string(),
        Some(slash) => path[..slash].to_string(),
        None => ".".to_string(),
    }
}

/// `getPluginConfigPatterns` and `getPluginProjectFilePatterns` of `WorkspaceWorker` for the enabled plugins: the
/// config file patterns (entries too, outside production) and the plugin's project patterns.
fn plugin_patterns(config: &Value, enabled: &[String]) -> Result<(Vec<String>, Vec<String>), Hand> {
    let mut configs = Vec::new();
    let mut projects = Vec::new();
    for plugin in table().iter().filter(|plugin| enabled.contains(&plugin.name)) {
        let setting = config.get(&plugin.name);
        if setting.is_some_and(|value| value.get("project").is_some()) {
            return hand(format!("{}: project patterns in the knip config", plugin.name));
        }
        let own = setting.and_then(override_of);
        let patterns = own.as_ref().and_then(|own| own.config.clone()).unwrap_or_else(|| plugin.config.clone());
        if patterns.iter().any(|pattern| pattern == FUNCTION) {
            return hand(format!("{}: config patterns from a function", plugin.name));
        }
        configs.extend(patterns);
        projects.extend(own.and_then(|own| own.entry).or_else(|| plugin.project.clone()).unwrap_or_default());
    }
    Ok((configs, projects))
}

/// `workspaceConfig[key] ? arrayify(...) : default` of `getConfigForWorkspace`.
pub(super) fn listed(config: &Value, key: &str, default: Vec<String>) -> Vec<String> {
    match config.get(key) {
        Some(Value::String(text)) if !text.is_empty() => vec![text.clone()],
        Some(Value::Array(items)) => items.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => default,
    }
}

/// `getDefaultWorkspaceConfig`: knip's `entry` and `project` for a workspace without them.
fn defaults() -> (Vec<String>, Vec<String>) {
    let extensions = EXTENSIONS.join(",");
    let base = "{index,cli,main}";
    let entry = vec![format!("{base}.{{{extensions}}}!"), format!("src/{base}.{{{extensions}}}!")];
    (entry, vec![format!("**/*.{{{extensions}}}!")])
}

/// A pattern that is production only on both ends is no pattern outside production.
fn outside_production(pattern: &str) -> bool {
    !(pattern.starts_with('!') && pattern.ends_with('!'))
}

/// `getEntryFilePatterns`.
fn user_entry(config: &Value) -> Vec<String> {
    listed(config, "entry", defaults().0).into_iter().filter(|pattern| outside_production(pattern)).collect()
}

/// `getProjectFilePatterns` with what `build` hands it: the production patterns of the plugins that skip the exports
/// analysis, the `project` inputs and the plugins' project patterns.
fn project_patterns(config: &Value, sorted: &Sorted, plugin_project: Vec<String>) -> Vec<String> {
    let project = listed(config, "project", defaults().1);
    if project.is_empty() {
        return Vec::new();
    }
    let mut patterns: Vec<String> = project.into_iter().filter(|pattern| outside_production(pattern)).collect();
    patterns.extend(sorted.production_skipped.iter().cloned());
    patterns.extend(sorted.project.iter().cloned());
    patterns.extend(plugin_project);
    patterns
}

/// The entry files: knip's `entry` globbed without gitignore, then per plugin group the entry and production inputs,
/// the manifest's entry files and (in the default group) the plugins' config file patterns, globbed with gitignore,
/// then the files that inputs resolved to. Only files with a script extension are entries (`addEntryPath`).
fn entry_files(
    tree: &Tree,
    config: &Value,
    manifest: &Value,
    sorted: &Sorted,
    plugin_configs: Vec<String>,
) -> Result<BTreeSet<String>, Hand> {
    let mut found: BTreeSet<String> = BTreeSet::new();
    found.extend(tree.glob(&user_entry(config), false)?);
    let manifest_files = tree.glob(&manifest_patterns(&tree.cwd, manifest), true)?;
    let mut plain = sorted.plain.clone();
    let default = plain.entry(String::new()).or_default();
    default.extend(plugin_configs);
    default.extend(manifest_files.iter().map(|file| paths::relative(&tree.cwd, file)));
    for patterns in plain.values().chain(sorted.skipped.values()) {
        found.extend(tree.glob(patterns, true)?);
    }
    found.extend(sorted.files.iter().cloned());
    Ok(found.into_iter().filter(|file| accepted(file)).collect())
}

/// `getToSourcePathsHandler` of `util/to-source-path.ts` without source maps: the manifest's entry specifiers as
/// absolute patterns.
fn manifest_patterns(cwd: &str, manifest: &Value) -> Vec<String> {
    manifest_specifiers(manifest)
        .into_iter()
        .map(|specifier| match specifier.strip_prefix('!') {
            _ if specifier.starts_with('/') => specifier.clone(),
            Some(rest) => format!("!{}", paths::join(cwd, rest)),
            None => paths::join(cwd, &specifier),
        })
        .collect()
}

/// `getEntrySpecifiersFromManifest` of `util/package-json.ts`.
fn manifest_specifiers(manifest: &Value) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let text = |value: Option<&Value>| value.and_then(Value::as_str).filter(|text| !text.is_empty()).map(String::from);
    for key in ["main", "module", "browser", "bin", "types", "typings"] {
        found.extend(text(manifest.get(key)));
    }
    if let Some(bin) = manifest.get("bin").and_then(Value::as_object) {
        found.extend(bin.values().filter_map(|id| text(Some(id))));
    }
    if let Some(exports) = manifest.get("exports").filter(|exports| truthy(Some(*exports))) {
        for item in export_targets(exports) {
            if item != "./*" && !item.trim().is_empty() {
                found.insert(expand_wildcards(&item));
            }
        }
    }
    if let Some(imports) = manifest.get("imports").and_then(Value::as_object) {
        for value in imports.iter().filter(|(key, _)| key.starts_with('#')).map(|(_, value)| value) {
            let items = export_targets(value);
            found.extend(items.into_iter().filter(|item| item.starts_with('.') && !item.contains('*')));
        }
    }
    found
}

/// `getEntriesFromExports`: every string of an `exports` map, and `!key` for a key set to `null`.
pub(super) fn export_targets(value: &Value) -> Vec<String> {
    let mut targets = Vec::new();
    match value {
        Value::String(text) => targets.push(text.clone()),
        Value::Object(map) => map.iter().for_each(|(prop, item)| add_target(prop, item, &mut targets)),
        Value::Array(items) => {
            items.iter().enumerate().for_each(|(index, item)| add_target(&index.to_string(), item, &mut targets));
        }
        _ => {}
    }
    targets
}

fn add_target(prop: &str, item: &Value, targets: &mut Vec<String>) {
    match item {
        Value::String(text) => targets.push(text.clone()),
        Value::Null if prop != "." => targets.push(format!("!{prop}")),
        Value::Object(_) | Value::Array(_) => targets.extend(export_targets(item)),
        _ => {}
    }
}

/// The three `replace` calls on an `exports` target in `getEntrySpecifiersFromManifest`.
fn expand_wildcards(item: &str) -> String {
    let mut text = item.to_string();
    if text.ends_with("/*") {
        text.truncate(text.len() - 2);
        text.push_str("/**");
    }
    text.replacen("/*.", "/**/*.", 1).replacen("/*/", "/**/", 1)
}

/// `hasAcceptedExtension` and `isInNodeModules` of `ProjectPrincipal`, with no compilers.
pub(super) fn accepted(path: &str) -> bool {
    let extension = path.rsplit_once('.').map(|(_, extension)| extension);
    !path.contains("node_modules") && extension.is_some_and(|extension| EXTENSIONS.contains(&extension))
}

pub(super) fn is_declaration(path: &str) -> bool {
    [".d.ts", ".d.mts", ".d.cts"].iter().any(|ending| path.ends_with(ending))
}

/// Declaration files are entries when the tsconfig includes them (`definitionPaths` in `build`), and ambient ones
/// are never unused; this port reads no tsconfig `include`, so a workspace with one goes back to knip.
fn declarations(tree: &Tree, dir: &Path, project: &BTreeSet<String>) -> Result<(), Hand> {
    if project.iter().any(|file| is_declaration(file)) {
        return hand("declaration files");
    }
    if !dir.join("tsconfig.json").exists() {
        return Ok(());
    }
    if tree.glob(&["**/*.d.{ts,mts,cts}".to_string()], false)?.is_empty() {
        Ok(())
    } else {
        hand("declaration files with a tsconfig")
    }
}

/// The files the entry files reach, entry files included: `walkAndAnalyze` of `ProjectPrincipal`, breadth first
/// over what each script file names, as the compiler resolves it. A file the engine could not read, or one that
/// names files by glob (`import.meta.glob`, `require.context`), goes back to knip.
fn walk(entries: &BTreeSet<String>) -> Result<HashSet<PathBuf>, Hand> {
    let modules = Modules::shared();
    take_unread();
    let mut queue: Vec<PathBuf> = entries.iter().map(PathBuf::from).collect();
    let mut visited: HashSet<PathBuf> = queue.iter().cloned().collect();
    let mut index = 0;
    while index < queue.len() {
        let file = queue[index].clone();
        index += 1;
        if !accepted(&file.to_string_lossy()) {
            continue;
        }
        if let Some(reason) = reads_more(&file) {
            return hand(format!("{reason} in {}", file.display()));
        }
        let named = modules.sources(&file);
        for target in named.iter().filter_map(|specifier| modules.followed(specifier, &file)) {
            if visited.insert(target.clone()) {
                queue.push(target);
            }
        }
    }
    match take_unread() {
        Some(file) => hand(format!("unread {file}")),
        None => Ok(visited),
    }
}

fn reads_more(file: &Path) -> Option<&'static str> {
    std::fs::read_to_string(file).ok().and_then(|text| more_reads(&text))
}

/// What makes knip read more from a file than the modules it names: files named by glob (`import.meta.glob`,
/// `require.context`), the entries of `handleCallExpression` and `handleNewExpression` (`require.resolve`,
/// `import.meta.resolve`, `new URL(.., import.meta.url)`, a `worker_threads` Worker, a `module` register, a
/// `child_process` call) and the imports `extractImportsFromComments` reads from comments. Read from the text, so a
/// file that only mentions one goes back to knip too.
pub(super) fn more_reads(text: &str) -> Option<&'static str> {
    let plain = [
        ("import.meta.glob", "import glob"),
        ("require.context", "import glob"),
        ("require.resolve", "require.resolve"),
        ("import.meta.resolve", "import.meta.resolve"),
        ("child_process", "child_process"),
        ("<reference", "reference comment"),
        ("@jsxImportSource", "jsx import source comment"),
        ("-environment", "test environment comment"),
        ("@import", "import comment"),
    ];
    if let Some((_, reason)) = plain.iter().find(|(needle, _)| text.contains(needle)) {
        return Some(reason);
    }
    let both = [
        ("new URL(", "import.meta.url", "URL entry"),
        ("Worker(", "worker_threads", "worker entry"),
        ("register(", "module", "module register"),
    ];
    if let Some((_, _, reason)) = both.iter().find(|(call, module, _)| text.contains(call) && text.contains(module)) {
        return Some(reason);
    }
    let comment = |line: &str| ["*", "/*", "//"].iter().any(|start| line.trim_start().starts_with(start));
    text.lines().any(|line| line.contains("import(") && comment(line)).then_some("import type in a comment")
}

/// The matchers of knip's `IssueCollector`: files matching `ignore` or `ignoreFiles` are not reported as unused
/// files, and no issue is reported in a file matching `ignore`.
pub(super) fn ignore_matchers(cwd: &str, config: &Value, keys: &[&str]) -> Result<Vec<GlobSet>, Hand> {
    let mut matchers = Vec::new();
    for key in keys {
        let patterns = listed(config, key, Vec::new()).into_iter().map(|pattern| match pattern.strip_prefix('!') {
            Some(rest) => format!("!{}", paths::join(cwd, rest)),
            None => paths::join(cwd, &pattern),
        });
        matchers.extend(matcher(patterns.collect())?);
    }
    Ok(matchers)
}

/// `createMatcher` of the `IssueCollector`: picomatch with `dot`, the negated patterns as `ignore` when a positive one
/// is given.
fn matcher(patterns: Vec<String>) -> Result<Option<GlobSet>, Hand> {
    let options = Options::new(true, false);
    let (negated, positive): (Vec<String>, Vec<String>) =
        patterns.into_iter().partition(|pattern| pattern.starts_with('!'));
    let built = match (positive.is_empty(), negated.is_empty()) {
        (true, true) => return Ok(None),
        (true, false) => GlobSet::new(&negated, &[], options),
        (false, _) => {
            let ignore: Vec<String> = negated.iter().map(|pattern| pattern[1..].to_string()).collect();
            GlobSet::new(&positive, &ignore, options)
        }
    };
    built.map(Some).ok_or_else(|| vec!["ignore pattern".to_string()])
}

pub(super) fn is_ignored(matchers: &[GlobSet], file: &str) -> Result<bool, Hand> {
    for matcher in matchers {
        match matcher.is_match(file) {
            Some(true) => return Ok(true),
            Some(false) => {}
            None => return hand("ignore pattern"),
        }
    }
    Ok(false)
}
