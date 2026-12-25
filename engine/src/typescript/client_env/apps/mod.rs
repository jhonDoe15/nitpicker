mod config;
pub mod entries;
mod frameworks;
pub mod names;
pub mod writes;

use regex::Regex;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, OnceLock};
use writes::Writes;

const CONFIG_ENDINGS: [&str; 6] = ["js", "mjs", "cjs", "ts", "mts", "cts"];
static PAGE_EXTENSIONS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"pageExtensions\s*:\s*(\[[^\]]*\])?").expect("pattern"));
static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"['"`]([^'"`]*)['"`]"#).expect("pattern"));

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bundler {
    Next,
    Vite,
    ReactScripts,
}

pub struct App {
    pub root: PathBuf,
    pub bundler: Bundler,
    text: String,
    pub settings: config::Settings,
    /// The folder is an app that Next.js serves, not a library that uses it.
    is_served: bool,
    writes: OnceLock<Writes>,
}

fn config_file(folder: &Path, stem: &str) -> Option<(PathBuf, String)> {
    CONFIG_ENDINGS.iter().find_map(|ending| {
        let file = folder.join(format!("{stem}.{ending}"));
        crate::engine::encoding::read_typescript(&file)
            .ok()
            .map(|text| (file, text))
    })
}

pub fn manifest(folder: &Path) -> Option<Value> {
    serde_json::from_str(&crate::engine::encoding::read_typescript(folder.join("package.json")).ok()?).ok()
}

fn lists(manifest: &Value, section: &str, name: &str) -> bool {
    manifest.get(section).and_then(|entries| entries.get(name)).is_some()
}

fn uses(manifest: &Value, name: &str) -> bool {
    ["dependencies", "devDependencies"]
        .iter()
        .any(|section| lists(manifest, section, name))
}

fn app(folder: &Path, bundler: Bundler, config: Option<(PathBuf, String)>, is_served: bool) -> App {
    let mut settings = config
        .as_ref()
        .map(|(file, text)| config::read(file, text, bundler))
        .unwrap_or_default();
    let text = config.map(|(_, text)| text).unwrap_or_default();
    let has_node = manifest(folder).is_some_and(|manifest| frameworks::has_node(&manifest));
    settings.provides_process |= has_node;
    settings.is_unreadable |= frameworks::is_filled_by_babel(folder, &text) || has_node && bundler != Bundler::Vite;
    App {
        root: folder.to_path_buf(),
        bundler,
        text,
        settings,
        is_served,
        writes: OnceLock::new(),
    }
}

fn react_scripts(folder: &Path) -> App {
    let overrides = config_file(folder, "craco.config").or_else(|| config_file(folder, "config-overrides"));
    app(folder, Bundler::ReactScripts, overrides, true)
}

fn at(folder: &Path) -> Option<Option<App>> {
    if let Some(config) = config_file(folder, "next.config") {
        return Some(Some(app(folder, Bundler::Next, Some(config), true)));
    }
    if let Some(config) = config_file(folder, "vite.config") {
        let other = manifest(folder).is_none_or(|manifest| {
            frameworks::has_other_prefix(&manifest, &config.1) || frameworks::is_library(folder, &manifest, &config.1)
        });
        return Some((!other).then(|| app(folder, Bundler::Vite, Some(config), true)));
    }
    let manifest = manifest(folder)?;
    let scripts = manifest.get("scripts").map(Value::to_string).unwrap_or_default();
    let is_served = ["next dev", "next build", "next start"]
        .iter()
        .any(|command| scripts.contains(command));
    if lists(&manifest, "dependencies", "next") {
        return Some(Some(app(folder, Bundler::Next, None, is_served)));
    }
    Some(uses(&manifest, "react-scripts").then(|| react_scripts(folder)))
}

impl App {
    /// The app of the nearest folder with a bundler config or a `package.json`.
    pub fn of(file: &Path, project: &Path) -> Option<App> {
        let folders = file
            .ancestors()
            .skip(1)
            .take_while(|folder| folder.starts_with(project));
        folders.into_iter().find_map(at).flatten()
    }

    /// Notes what the modules of the app put into the environment themselves.
    pub fn note(&self, writes: Writes) {
        let _ = self.writes.set(writes);
    }

    pub fn writes(&self) -> &Writes {
        self.writes.get_or_init(Writes::default)
    }

    /// Browser code finds a `process`, whose variables the config does not show.
    pub fn provides_process(&self) -> bool {
        self.settings.provides_process || self.writes().process
    }

    fn inside(&self, file: &Path) -> Option<String> {
        Some(file.strip_prefix(&self.root).ok()?.to_string_lossy().replace('\\', "/"))
    }

    /// A page of the pages router, whose default export also runs in the browser.
    pub fn is_page(&self, file: &Path, is_client: bool) -> bool {
        let Some(relative) = self.inside(file) else {
            return false;
        };
        let folder = |name: &str| self.root.join(name).is_dir();
        let page = match relative.strip_prefix("src/pages/") {
            Some(_) if folder("pages") || folder("app") => None,
            Some(page) => Some(page),
            None => relative.strip_prefix("pages/"),
        };
        let Some(page) = page else { return false };
        let route = page.split_once('.').map_or(page, |(name, _)| name);
        self.bundler == Bundler::Next
            && (self.is_served || is_client)
            && !page.starts_with("api/")
            && !matches!(route, "api" | "_document")
            && self.has_page_extension(page)
    }

    /// `instrumentation-client.*`, which Next.js runs in the browser before the app.
    pub fn is_client_start(&self, file: &Path) -> bool {
        let Some(relative) = self.inside(file) else {
            return false;
        };
        let name = relative.strip_prefix("src/").unwrap_or(&relative);
        self.bundler == Bundler::Next && name.starts_with("instrumentation-client.") && !name.contains('/')
    }

    /// A file that Create React App builds into the page.
    pub fn is_built_source(&self, file: &Path) -> bool {
        let Some(relative) = self.inside(file) else {
            return false;
        };
        let name = relative.rsplit('/').next().unwrap_or_default();
        let stem = name.split('.').next().unwrap_or_default();
        self.bundler == Bundler::ReactScripts
            && relative.starts_with("src/")
            && !matches!(stem, "setupProxy" | "setupTests")
    }

    fn has_page_extension(&self, page: &str) -> bool {
        let Some(found) = PAGE_EXTENSIONS.captures(&self.text) else {
            return true;
        };
        let Some(listed) = found.get(1) else {
            return false;
        };
        QUOTED
            .captures_iter(listed.as_str())
            .any(|each| page.ends_with(&format!(".{}", &each[1])))
    }
}
