//! The compiler options a `tsconfig.json` or `jsconfig.json` gives module resolution, read as
//! `parseJsonConfigFileContent` reads them: `extends` chains, options made absolute against their own config,
//! `${configDir}`, and an option that is there but has no usable value clearing what a parent set.
use super::json::{self, Json, insert};
use super::paths;
use oxc_resolver::{ResolveOptions, Resolver};
use std::path::Path;
use std::sync::OnceLock;

const TEMPLATE: &str = "${configDir}";

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub base_url: Option<String>,
    pub paths: Option<Json>,
    pub paths_base_path: Option<String>,
    pub root_dirs: Option<Vec<String>>,
    pub module_suffixes: Option<Vec<String>>,
    pub custom_conditions: Vec<String>,
    pub out_dir: Option<String>,
    pub declaration_dir: Option<String>,
    pub root_dir: Option<String>,
    pub config_file_path: Option<String>,
    pub package_exports: Option<bool>,
    pub package_imports: Option<bool>,
    pub preserve_symlinks: bool,
    /// An import that nothing uses stays, instead of being removed.
    pub keeps_unused_imports: bool,
    pub unsure: Option<String>,
}

type Bag = Vec<(String, Json)>;

fn is_template(text: &str) -> bool {
    text.to_ascii_lowercase().starts_with(&TEMPLATE.to_ascii_lowercase())
}

fn file_path(text: &str, base: &str) -> Json {
    if is_template(text) {
        return Json::Text(text.to_string());
    }
    let found = paths::absolute(&paths::slashes(text), base);
    Json::Text(if found.is_empty() { ".".to_string() } else { found })
}

/// One option as `convertJsonOption` converts it; `Undefined` when the value has the wrong type.
fn converted(name: &str, value: &Json, base: &str) -> Option<Json> {
    let text_list = |keep_empty: bool, as_path: bool| match value {
        Json::List(items) => Json::List(
            items
                .iter()
                .filter_map(|item| match item {
                    Json::Text(text) if as_path => Some(file_path(text, base)),
                    Json::Text(text) if keep_empty || !text.is_empty() => Some(Json::Text(text.clone())),
                    _ if keep_empty => Some(Json::Text("undefined".into())),
                    _ => None,
                })
                .collect(),
        ),
        _ => Json::Undefined,
    };
    Some(match name {
        "baseUrl" | "outDir" | "declarationDir" | "rootDir" => match value {
            Json::Text(text) => file_path(text, base),
            _ => Json::Undefined,
        },
        "paths" if value.is_object_like() => value.clone(),
        "paths" => Json::Undefined,
        "rootDirs" => text_list(false, true),
        "customConditions" => text_list(false, false),
        "moduleSuffixes" => text_list(true, false),
        "resolvePackageJsonExports"
        | "resolvePackageJsonImports"
        | "preserveSymlinks"
        | "verbatimModuleSyntax"
        | "preserveValueImports" => match value {
            Json::Bool(flag) => Json::Bool(*flag),
            _ => Json::Undefined,
        },
        _ => return None,
    })
}

fn own_options(config: &Json, base: &str) -> Bag {
    let mut bag = Bag::new();
    let Some(compiler) = config.get("compilerOptions").filter(|options| options.is_object_like()) else { return bag };
    for key in compiler.keys() {
        if let Some(value) = compiler.get(key).and_then(|value| converted(key, value, base)) {
            insert(&mut bag, key.to_string(), value);
        }
    }
    if bag.iter().any(|(key, value)| key == "paths" && value.is_truthy()) {
        insert(&mut bag, "pathsBasePath".into(), Json::Text(base.to_string()));
    }
    bag
}

/// How the compiler finds a config named like a package in `extends`: its `exports`, else the `tsconfig` field of
/// its `package.json`, else its `tsconfig.json`.
fn package_configs() -> &'static Resolver {
    static PACKAGES: OnceLock<Resolver> = OnceLock::new();
    PACKAGES.get_or_init(|| {
        Resolver::new(ResolveOptions {
            condition_names: vec!["node".into(), "import".into()],
            extensions: vec![".json".into()],
            main_fields: vec!["tsconfig".into()],
            main_files: vec!["tsconfig".into()],
            ..ResolveOptions::default()
        })
    })
}

/// The file an `extends` entry names, as `getExtendsConfigPath` finds it.
pub(super) fn extended_file(written: &str, base: &str) -> Option<String> {
    let written = paths::slashes(written);
    if paths::is_rooted(&written) || written.starts_with("./") || written.starts_with("../") {
        let found = paths::absolute(&written, base);
        if paths::file_exists(&found) || found.ends_with(".json") {
            return Some(found);
        }
        let with_json = format!("{found}.json");
        return paths::file_exists(&with_json).then_some(with_json);
    }
    if written.is_empty() {
        return None;
    }
    let found = package_configs().resolve(Path::new(base), &written).ok()?;
    Some(paths::slashes(&found.into_path_buf().to_string_lossy()))
}

pub(super) fn extended_list(config: &Json) -> Vec<String> {
    match config.get("extends") {
        Some(Json::Text(one)) => vec![one.clone()],
        Some(Json::List(many)) => many.iter().filter_map(Json::text).map(String::from).collect(),
        _ => Vec::new(),
    }
}

/// The options of one config with those of its parents under them; `None` for a parent that cannot be used.
fn parsed(config: &Json, file: &str, stack: &[String]) -> Bag {
    let base = paths::directory(file);
    let own = own_options(config, &base);
    let parents = extended_list(config);
    if parents.is_empty() && config.get("extends").is_none() {
        return own;
    }
    let stack: Vec<String> = stack.iter().cloned().chain(std::iter::once(file.to_string())).collect();
    let mut merged = Bag::new();
    for parent in parents.iter().filter_map(|parent| extended_file(parent, &base)) {
        if stack.contains(&parent) {
            continue;
        }
        let Some(text) = paths::read_text(&parent) else { continue };
        let read = json::read(&text);
        if read.broken {
            continue;
        }
        for (key, value) in parsed(&read.value, &parent, &stack) {
            insert(&mut merged, key, value);
        }
    }
    for (key, value) in own {
        insert(&mut merged, key, value);
    }
    merged
}

fn substituted(text: &str, base: &str) -> String {
    if !is_template(text) {
        return text.to_string();
    }
    paths::absolute(&text.replacen(TEMPLATE, "./", 1), base)
}

fn substitute(value: &Json, base: &str) -> Json {
    match value {
        Json::Text(text) => Json::Text(substituted(text, base)),
        Json::List(items) => Json::List(items.iter().map(|item| substitute(item, base)).collect()),
        Json::Object(entries) => {
            Json::Object(entries.iter().map(|(key, item)| (key.clone(), substitute(item, base))).collect())
        }
        other => other.clone(),
    }
}

/// The config file read leniently, as `ts.readConfigFile` reads it; a file that cannot be read is `{}`.
pub fn raw(file: &str) -> Json {
    paths::read_text(file).map_or(Json::Object(Vec::new()), |text| json::read(&text).value)
}

/// What `parsedTsconfig(file).options` holds for module resolution, as an ordered bag of option values.
pub fn options_bag(file: &str) -> Bag {
    let base = paths::directory(file);
    let mut bag = parsed(&raw(file), file, &[]);
    for (key, value) in bag.iter_mut() {
        if matches!(key.as_str(), "baseUrl" | "outDir" | "declarationDir" | "rootDir" | "rootDirs" | "paths") {
            *value = substitute(value, &base);
        }
    }
    insert(&mut bag, "configFilePath".into(), Json::Text(paths::slashes(file)));
    bag
}

fn get<'b>(bag: &'b Bag, key: &str) -> Option<&'b Json> {
    bag.iter().find(|(name, _)| name == key).map(|(_, value)| value).filter(|value| **value != Json::Undefined)
}

fn texts(value: Option<&Json>) -> Option<Vec<String>> {
    match value {
        Some(Json::List(items)) => Some(items.iter().filter_map(Json::text).map(String::from).collect()),
        _ => None,
    }
}

pub fn options_of(bag: &Bag) -> Options {
    let text = |key: &str| get(bag, key).and_then(Json::text).map(String::from);
    let flag = |key: &str| match get(bag, key) {
        Some(Json::Bool(value)) => Some(*value),
        _ => None,
    };
    Options {
        base_url: text("baseUrl"),
        paths: get(bag, "paths").cloned(),
        paths_base_path: text("pathsBasePath"),
        root_dirs: texts(get(bag, "rootDirs")),
        module_suffixes: texts(get(bag, "moduleSuffixes")),
        custom_conditions: texts(get(bag, "customConditions")).unwrap_or_default(),
        out_dir: text("outDir"),
        declaration_dir: text("declarationDir"),
        root_dir: text("rootDir"),
        config_file_path: text("configFilePath"),
        package_exports: flag("resolvePackageJsonExports"),
        package_imports: flag("resolvePackageJsonImports"),
        preserve_symlinks: flag("preserveSymlinks").unwrap_or(false),
        keeps_unused_imports: flag("verbatimModuleSyntax").or(flag("preserveValueImports")).unwrap_or(false),
        unsure: None,
    }
}

/// A reference's `path` as `textOf` reads it, then the config it names when that file is there.
fn referenced(directory: &str, reference: &Json) -> Option<String> {
    let written = match reference.get("path") {
        Some(Json::Text(text)) => text.clone(),
        Some(Json::Null) => "null".into(),
        Some(Json::Bool(flag)) => flag.to_string(),
        Some(Json::Number(number)) => format!("{number}"),
        Some(Json::Object(_)) => "[object Object]".into(),
        Some(Json::List(_)) => return None,
        _ => "undefined".into(),
    };
    let target = paths::absolute(&paths::slashes(&written), directory);
    let name = paths::base_name(&target);
    let json = name.rfind('.').is_some_and(|dot| dot > 0 && &name[dot..] == ".json");
    let file = if json { target } else { paths::combine(&target, "tsconfig.json") };
    Path::new(&file).exists().then_some(file)
}

fn has_mapping(bag: &Bag) -> bool {
    get(bag, "paths").is_some() || get(bag, "baseUrl").is_some()
}

/// `configuredOptions`: the config's options, with the path mapping of the first referenced config that has one
/// when the config has none of its own.
pub fn configured(file: &str) -> Options {
    let mut bag = options_bag(file);
    let mut unsure = unsure_in(file, &mut Vec::new());
    if !has_mapping(&bag) {
        let references = match raw(file).get("references") {
            Some(Json::List(items)) => items.clone(),
            _ => Vec::new(),
        };
        let directory = paths::directory(file);
        let others: Vec<String> = references.iter().filter_map(|reference| referenced(&directory, reference)).collect();
        unsure = unsure.or_else(|| others.iter().find_map(|other| unsure_in(other, &mut Vec::new())));
        let mapping = others.iter().map(|other| options_bag(other)).find(has_mapping);
        for key in ["paths", "pathsBasePath", "baseUrl"] {
            if let Some(value) = mapping.as_ref().and_then(|mapping| get(mapping, key)) {
                insert(&mut bag, key.to_string(), value.clone());
            }
        }
    }
    let unusable = |targets: &Json| match targets {
        Json::List(items) => items.iter().any(|item| item.text().is_none()),
        other => *other == Json::Null,
    };
    let throws =
        matches!(get(&bag, "paths"), Some(Json::Object(entries)) if entries.iter().any(|(_, targets)| unusable(targets)));
    Options { unsure: unsure.or_else(|| throws.then(|| file.to_string())), ..options_of(&bag) }
}

/// The first config of an `extends` chain that this reader may read otherwise than the compiler does.
fn unsure_in(file: &str, seen: &mut Vec<String>) -> Option<String> {
    if seen.iter().any(|known| known == file) {
        return None;
    }
    seen.push(file.to_string());
    let read = json::read(&paths::read_text(file)?);
    if read.unsure {
        return Some(file.to_string());
    }
    let base = paths::directory(file);
    let parents: Vec<String> = extended_list(&read.value).iter().filter_map(|parent| extended_file(parent, &base)).collect();
    parents.iter().find_map(|parent| unsure_in(parent, seen))
}
