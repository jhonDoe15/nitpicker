//! The compiler config the typed checks run with: the project's own, written so that TypeScript 7 takes it and with
//! the files the checks read.
use super::workspace::entries::set;
use crate::typescript::sibling_files::text::resolve;
use crate::typescript::types::forgotten::is_forgotten;
use serde::ser::{Serialize, SerializeMap, Serializer};
use serde_json::{Value, json};
use std::path::Path;
use tsrs_ast::Diagnostic;
use tsrs_core::{CompilerOptions, JsxEmit, ModuleKind, ModuleResolutionKind, P, ScriptTarget, Tristate};
use tsrs_tsoptions::tsconfigparsing::{self, ParseConfigHost};
use tsrs_vfs::{FS, osvfs};

/// Said of a config whose globs take no file, which the files added later make good.
const NO_INPUTS: i32 = 18003;

pub type Paths = Vec<(String, Vec<String>)>;

/// The project's config with the options that the checks change.
pub struct Config {
    file: String,
    options: CompilerOptions,
    /// The files its globs take.
    pub files: Vec<String>,
    /// The project's `paths` over those of the workspace's packages, as written.
    pub paths: Paths,
}

struct Host(String);

impl ParseConfigHost for Host {
    fn fs(&self) -> &dyn FS {
        osvfs::fs()
    }

    fn get_current_directory(&self) -> &str {
        &self.0
    }
}

enum Setting {
    Plain(Value),
    /// In the order the compiler tries them in.
    Paths(Paths),
}

impl Serialize for Setting {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Setting::Plain(value) => value.serialize(serializer),
            Setting::Paths(paths) => ordered(paths, serializer),
        }
    }
}

/// An object with its keys as they are listed.
fn ordered<S: Serializer, Held: Serialize>(entries: &[(String, Held)], serializer: S) -> Result<S::Ok, S::Error> {
    let mut map = serializer.serialize_map(Some(entries.len()))?;
    for (key, value) in entries {
        map.serialize_entry(key, value)?;
    }
    map.end()
}

struct Settings(Vec<(String, Setting)>);

impl Serialize for Settings {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        ordered(&self.0, serializer)
    }
}

impl Settings {
    fn set(&mut self, name: &str, value: impl Into<Value>) {
        set(&mut self.0, name.to_string(), Setting::Plain(value.into()));
    }
}

#[derive(serde::Serialize)]
struct Written<'c> {
    extends: &'c str,
    #[serde(rename = "compilerOptions")]
    options: Settings,
    files: &'c [String],
    include: [&'c str; 0],
    exclude: [&'c str; 0],
}

/// Whether the project's own TypeScript is older than 6, whose defaults 7 has too.
fn is_before_typescript_6(folder: &str) -> bool {
    let manifests = Path::new(folder)
        .ancestors()
        .map(|folder| folder.join("node_modules/typescript/package.json"));
    let text = manifests
        .into_iter()
        .find_map(|file| std::fs::read_to_string(file).ok());
    let manifest: Option<Value> = text.and_then(|text| serde_json::from_str(&text).ok());
    let version = manifest.as_ref().and_then(|manifest| manifest["version"].as_str());
    let major = version.and_then(|version| version.split('.').next()?.parse::<u32>().ok());
    major.is_some_and(|major| major < 6)
}

/// Whether a package replaces one of the compiler's library files, which only an option allows since TypeScript 6.
fn replaces_libraries(folder: &str) -> bool {
    Path::new(folder).ancestors().any(|folder| {
        let packages = std::fs::read_dir(folder.join("node_modules/@typescript"));
        packages.is_ok_and(|mut packages| {
            packages
                .any(|package| package.is_ok_and(|package| package.file_name().to_string_lossy().starts_with("lib-")))
        })
    })
}

fn said(paths: &CompilerOptions) -> Paths {
    let mapping = paths.paths.iter().flat_map(|paths| paths.iter());
    mapping
        .map(|(pattern, targets)| (pattern.clone(), targets.clone().unwrap_or_default()))
        .collect()
}

/// What the config has at the place of a problem.
fn written_at(problem: &Diagnostic) -> &'static str {
    let place = problem.pos().zip(problem.end());
    let written = problem.file().zip(place).and_then(|(file, (start, end))| {
        let place = usize::try_from(start).ok()?..usize::try_from(end).ok()?;
        file.text().get(place)
    });
    written.unwrap_or_default()
}

fn refuse(problems: impl Iterator<Item = P<Diagnostic>>, help: Option<&str>) -> Result<(), String> {
    let found: Vec<String> = problems
        .filter(|problem| problem.code() != NO_INPUTS)
        .map(|problem| (problem, problem.localize()))
        .filter(|(problem, text)| !is_forgotten(problem.code().into(), text, written_at(problem)))
        .map(|(_, text)| text)
        .collect();
    if found.is_empty() {
        return Ok(());
    }
    let help = help.map(|help| format!(" {help}")).unwrap_or_default();
    Err(format!(
        "The TypeScript config could not be read: {}{help}",
        found.join("; ")
    ))
}

impl Config {
    /// Reads the config `file`, which lies in the project's folder. `help` says where to read on when that fails.
    pub fn read(file: &str, help: Option<&str>, project_root: &str, workspace: Paths) -> Result<Config, String> {
        let allowed = CompilerOptions {
            allow_js: Tristate::True,
            ..CompilerOptions::default()
        };
        let host = Host(project_root.to_string());
        let (parsed, unread) =
            tsconfigparsing::get_parsed_command_line_of_config_file(file, Some(&allowed), None, &host, None);
        let errors = parsed.iter().flat_map(|parsed| &parsed.errors).chain(&unread);
        refuse(errors.copied(), help)?;
        let parsed = parsed.ok_or_else(|| format!("The TypeScript config {file} could not be read"))?;
        let options: CompilerOptions = parsed.compiler_options().map_or_default(|options| (*options).clone());
        let mut paths = workspace;
        for (pattern, targets) in said(&options) {
            set(&mut paths, pattern, targets);
        }
        Ok(Config {
            file: file.to_string(),
            files: parsed.file_names().to_vec(),
            options,
            paths,
        })
    }

    pub fn base_url(&self) -> Option<&str> {
        Some(self.options.base_url.as_str()).filter(|base| !base.is_empty())
    }

    /// The folder the project's `paths` start from where the config says none.
    fn paths_base<'c>(&'c self, root: &'c str) -> &'c str {
        let base = Some(self.options.paths_base_path.as_str()).filter(|base| !base.is_empty());
        base.unwrap_or(root)
    }

    /// The `paths` with whole targets, as names are matched with them without the compiler.
    pub fn aliases(&self, root: &str) -> Paths {
        absolute(&self.paths, self.paths_base(root))
    }

    /// What a project gets when it leaves an option out and its TypeScript is older than 6.
    fn older_defaults(&self, root: &str, settings: &mut Settings) {
        let options = &self.options;
        let has_no_target = options.target == ScriptTarget::NONE;
        let has_no_module = options.module == ModuleKind::NONE;
        let uses_common_js = has_no_module && (has_no_target || options.target < ScriptTarget::ES2015);
        if uses_common_js {
            settings.set("module", "preserve");
        }
        let has_no_resolution = options.module_resolution == ModuleResolutionKind::UNKNOWN;
        if has_no_resolution && (uses_common_js || options.module == ModuleKind::COMMON_JS) {
            without_package_exports(settings);
        }
        if options.lib_replacement == Tristate::Unknown && replaces_libraries(root) {
            settings.set("libReplacement", true);
        }
        let module_sets_target = options.module >= ModuleKind::NODE16 && options.module <= ModuleKind::NODE_NEXT;
        if has_no_target && !module_sets_target && options.use_define_for_class_fields == Tristate::Unknown {
            settings.set("useDefineForClassFields", false);
        }
    }

    /// Says what TypeScript 7 took options away for in the options it has.
    fn replaced_options(&self, settings: &mut Settings) {
        let options = &self.options;
        let resolution = options.module_resolution;
        let has_node_module = options.module >= ModuleKind::NODE16 && options.module <= ModuleKind::NODE_NEXT;
        if !has_node_module && resolution == ModuleResolutionKind::NODE16 {
            settings.set("module", "node16");
        } else if !has_node_module && resolution == ModuleResolutionKind::NODE_NEXT {
            settings.set("module", "nodenext");
        } else if [ModuleKind::AMD, ModuleKind::UMD, ModuleKind::SYSTEM].contains(&options.module) {
            settings.set("module", "preserve");
        }
        if !options.out_file.is_empty() {
            settings.set("outFile", Value::Null);
        }
        if let Some(base) = self.base_url() {
            let mut paths = absolute(&self.paths, base);
            let bare = resolve(base, "*");
            match paths.iter_mut().find(|(pattern, _)| pattern == "*") {
                Some((_, targets)) => targets.push(bare),
                None => paths.push(("*".to_string(), vec![bare])),
            }
            set(&mut settings.0, "paths".to_string(), Setting::Paths(paths));
            settings.set("baseUrl", Value::Null);
        }
        if options.target == ScriptTarget::ES5 {
            settings.set("target", "ES2015");
        }
        if resolution == ModuleResolutionKind::NODE10 {
            without_package_exports(settings);
        }
        if [ModuleResolutionKind::CLASSIC, ModuleResolutionKind::NODE10].contains(&resolution) {
            settings.set("moduleResolution", Value::Null);
        }
        let refused = [
            ("esModuleInterop", options.es_module_interop == Tristate::False),
            (
                "allowSyntheticDefaultImports",
                options.allow_synthetic_default_imports == Tristate::False,
            ),
            ("alwaysStrict", options.always_strict == Tristate::False),
            ("downlevelIteration", options.downlevel_iteration != Tristate::Unknown),
        ];
        for (name, _) in refused.into_iter().filter(|(_, is_refused)| *is_refused) {
            settings.set(name, Value::Null);
        }
    }

    /// The text of the config that has exactly `files`, each on a line of its own: the compiler repeats the whole
    /// line in every problem it has with a file.
    pub fn text(&self, root: &str, files: &[String]) -> String {
        let mut settings = Settings(Vec::new());
        if is_before_typescript_6(root) {
            self.older_defaults(root, &mut settings);
        }
        for (name, value) in [
            ("noEmit", true),
            ("allowJs", true),
            ("checkJs", false),
            ("skipLibCheck", true),
        ] {
            settings.set(name, value);
        }
        settings.set("types", json!([]));
        let mut type_roots = self.options.get_effective_type_roots(root).0;
        let mut known = std::collections::HashSet::new();
        type_roots.retain(|folder| known.insert(folder.clone()));
        settings.set("typeRoots", type_roots);
        if self.options.jsx == JsxEmit::NONE {
            settings.set("jsx", "react-jsx");
        }
        if self.options.root_dir.is_empty() {
            settings.set("rootDir", "/");
        }
        let base = self.base_url().unwrap_or(self.paths_base(root));
        let paths = Setting::Paths(absolute(&self.paths, base));
        set(&mut settings.0, "paths".to_string(), paths);
        self.replaced_options(&mut settings);
        let written = Written {
            extends: &self.file,
            options: settings,
            files,
            include: [],
            exclude: [],
        };
        serde_json::to_string_pretty(&written).expect("a config is JSON")
    }
}

fn without_package_exports(settings: &mut Settings) {
    settings.set("resolvePackageJsonExports", false);
    settings.set("resolvePackageJsonImports", false);
}

fn absolute(paths: &Paths, base: &str) -> Paths {
    let whole = |targets: &Vec<String>| targets.iter().map(|target| resolve(base, target)).collect();
    paths
        .iter()
        .map(|(pattern, targets)| (pattern.clone(), whole(targets)))
        .collect()
}
