mod config;
pub mod entries;
pub mod names;

use regex::Regex;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const CONFIG_ENDINGS: [&str; 6] = ["js", "mjs", "cjs", "ts", "mts", "cts"];
/// Frameworks on Vite that also run the code on a server, or that choose their own prefix.
const OTHER_PREFIXES: [&str; 25] = [
    "astro",
    "@sveltejs/kit",
    "nuxt",
    "@remix-run/dev",
    "@react-router/dev",
    "@tanstack/react-start",
    "@tanstack/solid-start",
    "@tanstack/start",
    "vinxi",
    "@solidjs/start",
    "@builder.io/qwik",
    "@qwik.dev/core",
    "@analogjs/platform",
    "vike",
    "vite-plugin-ssr",
    "wxt",
    "plasmo",
    "electron-vite",
    "rakkasjs",
    "rari",
    "waku",
    "vitepress",
    "vinext",
    "rwsdk",
    "@vitejs/plugin-rsc",
];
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
}

fn config_file(folder: &Path, stem: &str) -> Option<(PathBuf, String)> {
    CONFIG_ENDINGS.iter().find_map(|ending| {
        let file = folder.join(format!("{stem}.{ending}"));
        std::fs::read_to_string(&file).ok().map(|text| (file, text))
    })
}

pub fn manifest(folder: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(folder.join("package.json")).ok()?).ok()
}

fn lists(manifest: &Value, section: &str, name: &str) -> bool {
    manifest.get(section).and_then(|entries| entries.get(name)).is_some()
}

fn uses(manifest: &Value, name: &str) -> bool {
    ["dependencies", "devDependencies"].iter().any(|section| lists(manifest, section, name))
}

fn app(folder: &Path, bundler: Bundler, config: Option<(PathBuf, String)>, is_served: bool) -> App {
    let settings = config.as_ref().map(|(file, text)| config::read(file, text, bundler)).unwrap_or_default();
    let text = config.map(|(_, text)| text).unwrap_or_default();
    App { root: folder.to_path_buf(), bundler, text, settings, is_served }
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
        let other = manifest(folder).is_none_or(|manifest| OTHER_PREFIXES.iter().any(|name| uses(&manifest, name)));
        return Some((!other).then(|| app(folder, Bundler::Vite, Some(config), true)));
    }
    let manifest = manifest(folder)?;
    let scripts = manifest.get("scripts").map(Value::to_string).unwrap_or_default();
    let is_served = ["next dev", "next build", "next start"].iter().any(|command| scripts.contains(command));
    if lists(&manifest, "dependencies", "next") {
        return Some(Some(app(folder, Bundler::Next, None, is_served)));
    }
    Some(uses(&manifest, "react-scripts").then(|| react_scripts(folder)))
}

impl App {
    /// The app of the nearest folder with a bundler config or a `package.json`.
    pub fn of(file: &Path, project: &Path) -> Option<App> {
        let folders = file.ancestors().skip(1).take_while(|folder| folder.starts_with(project));
        folders.into_iter().find_map(at).flatten()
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
        QUOTED.captures_iter(listed.as_str()).any(|each| page.ends_with(&format!(".{}", &each[1])))
    }
}
