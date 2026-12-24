//! The app a file belongs to, and which environment variables its bundler puts into browser code.
use regex::Regex;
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
/// Settings that name variables the config does not spell out.
static UNREADABLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"EnvironmentPlugin|DefinePlugin|dotenv|vite-plugin-(?:environment|env)|envPrefix|loadEnv\(|\bdefine\s*:\s*[^{\s]|\benv\s*:\s*[^{\s]|\benv\s*:\s*\{[^}]*\.\.\.|\bdefine\s*:\s*\{[^}]*(?:\.\.\.|\[)|[{,]\s*env\s*[,}]",
    )
    .expect("pattern")
});

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bundler {
    Next,
    Vite,
}

pub struct App {
    pub root: PathBuf,
    pub bundler: Bundler,
    config: String,
}

fn config_text(folder: &Path, stem: &str) -> Option<String> {
    CONFIG_ENDINGS.iter().find_map(|ending| std::fs::read_to_string(folder.join(format!("{stem}.{ending}"))).ok())
}

fn manifest(folder: &Path) -> Option<serde_json::Value> {
    serde_json::from_str(&std::fs::read_to_string(folder.join("package.json")).ok()?).ok()
}

fn lists(manifest: &serde_json::Value, section: &str, name: &str) -> bool {
    manifest.get(section).and_then(|entries| entries.get(name)).is_some()
}

fn runs_on_other_framework(folder: &Path) -> bool {
    let Some(manifest) = manifest(folder) else { return true };
    let sections = ["dependencies", "devDependencies"];
    OTHER_PREFIXES.iter().any(|name| sections.iter().any(|section| lists(&manifest, section, name)))
}

fn at(folder: &Path) -> Option<Option<App>> {
    let app = |bundler, config| Some(App { root: folder.to_path_buf(), bundler, config });
    if let Some(config) = config_text(folder, "next.config") {
        return Some(app(Bundler::Next, config));
    }
    if let Some(config) = config_text(folder, "vite.config") {
        return Some(if runs_on_other_framework(folder) { None } else { app(Bundler::Vite, config) });
    }
    let manifest = manifest(folder)?;
    Some(if lists(&manifest, "dependencies", "next") { app(Bundler::Next, String::new()) } else { None })
}

impl App {
    /// The app of the nearest folder with a bundler config or a `package.json`.
    pub fn of(file: &Path, project: &Path) -> Option<App> {
        let folders = file.ancestors().skip(1).take_while(|folder| folder.starts_with(project));
        folders.into_iter().find_map(at).flatten()
    }

    /// The config may put variables into the browser code that it does not name.
    pub fn is_unreadable(&self) -> bool {
        UNREADABLE.is_match(&self.config)
    }

    /// The config names the variable other than by reading it, as the `env` and `define` settings do.
    pub fn names(&self, variable: &str) -> bool {
        self.config.match_indices(variable).any(|(at, _)| {
            let before = self.config[..at].trim_end_matches(['\'', '"', '[']);
            let after = self.config[at + variable.len()..].chars().next();
            let whole = !after.is_some_and(|next| next.is_ascii_alphanumeric() || next == '_')
                && !before.ends_with(|last: char| last.is_ascii_alphanumeric() || last == '_');
            whole && !before.ends_with("env.") && !before.ends_with("env")
        })
    }

    /// A page of the pages router, whose default export also runs in the browser.
    pub fn is_page(&self, file: &Path) -> bool {
        let Ok(relative) = file.strip_prefix(&self.root) else { return false };
        let relative = relative.to_string_lossy().replace('\\', "/");
        let within = relative.strip_prefix("src/").unwrap_or(&relative);
        let Some(page) = within.strip_prefix("pages/") else { return false };
        self.bundler == Bundler::Next && !page.starts_with("api/") && !page.starts_with("_document.")
    }
}
