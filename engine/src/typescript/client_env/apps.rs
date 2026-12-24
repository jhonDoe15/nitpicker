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
    let signs = [
        r"EnvironmentPlugin|DefinePlugin|dotenv|vite-plugin-(?:environment|env)|import-meta-env|envPrefix",
        r#"['"](?:process\.env|import\.meta\.env)['"]"#,
        r"loadEnv\(|mergeConfig\(|onfig\.(?:env|define)\s*=[^=]",
        r"\b(?:env|define)\s*:\s*[^{\s]|[{,]\s*env\s*[,}]",
        r"\benv\s*:\s*\{(?:[^{}]|\{[^{}]*\})*\.\.\.|\bdefine\s*:\s*\{(?:[^{}]|\{[^{}]*\})*(?:\.\.\.|\[)",
    ];
    Regex::new(&signs.join("|")).expect("pattern")
});
/// The config is built from another file of the project, which may set the variables.
static INHERITED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"import\s+(?:\{\s*)?(\w+)[^;\n]*from\s*['"]\.{1,2}/|(\w+)\s*=\s*require\(\s*['"]\.{1,2}/"#)
        .expect("pattern")
});
static PAGE_EXTENSIONS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"pageExtensions\s*:\s*(\[[^\]]*\])?").expect("pattern"));
static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"['"`]([^'"`]*)['"`]"#).expect("pattern"));

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bundler {
    Next,
    Vite,
}

pub struct App {
    pub root: PathBuf,
    pub bundler: Bundler,
    config: String,
    /// The config may put variables into the browser code that it does not name.
    pub is_unreadable: bool,
    /// The folder is an app that Next.js serves, not a library that uses it.
    is_served: bool,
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
    let app = |bundler, config: String, is_served| {
        let is_unreadable = is_unreadable(&config);
        Some(App { root: folder.to_path_buf(), bundler, config, is_unreadable, is_served })
    };
    if let Some(config) = config_text(folder, "next.config") {
        return Some(app(Bundler::Next, config, true));
    }
    if let Some(config) = config_text(folder, "vite.config") {
        return Some(if runs_on_other_framework(folder) { None } else { app(Bundler::Vite, config, true) });
    }
    let manifest = manifest(folder)?;
    let scripts = manifest.get("scripts").map(serde_json::Value::to_string).unwrap_or_default();
    let is_served = ["next dev", "next build", "next start"].iter().any(|command| scripts.contains(command));
    Some(if lists(&manifest, "dependencies", "next") { app(Bundler::Next, String::new(), is_served) } else { None })
}

fn is_unreadable(config: &str) -> bool {
    let inherited = INHERITED.captures_iter(config).any(|found| {
        let name = found.get(1).or(found.get(2)).map_or("", |name| name.as_str());
        config.match_indices(&format!("...{name}")).any(|(at, _)| !config[..at].trim_end().ends_with('['))
    });
    inherited || UNREADABLE.is_match(config)
}

impl App {
    /// The app of the nearest folder with a bundler config or a `package.json`.
    pub fn of(file: &Path, project: &Path) -> Option<App> {
        let folders = file.ancestors().skip(1).take_while(|folder| folder.starts_with(project));
        folders.into_iter().find_map(at).flatten()
    }

    /// The config names the variable other than by reading it, as the `env` and `define` settings do.
    pub fn names(&self, variable: &str) -> bool {
        self.config.match_indices(variable).any(|(at, _)| {
            let (before, after) = (&self.config[..at], &self.config[at + variable.len()..]);
            let within = |next: Option<char>| next.is_some_and(|next| next.is_ascii_alphanumeric() || next == '_');
            if within(after.chars().next()) || within(before.chars().next_back()) {
                return false;
            }
            let defined = ["process.env.", "import.meta.env."].iter().any(|read| {
                before.strip_suffix(read).is_some_and(|start| start.ends_with(['\'', '"', '`']))
                    && after.starts_with(['\'', '"', '`'])
            });
            defined || !before.trim_end_matches(['\'', '"', '[', '.', '?']).ends_with("env")
        })
    }

    /// A page of the pages router, whose default export also runs in the browser.
    pub fn is_page(&self, file: &Path, is_client: bool) -> bool {
        let Ok(relative) = file.strip_prefix(&self.root) else { return false };
        let relative = relative.to_string_lossy().replace('\\', "/");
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

    fn has_page_extension(&self, page: &str) -> bool {
        let Some(found) = PAGE_EXTENSIONS.captures(&self.config) else { return true };
        let Some(listed) = found.get(1) else { return false };
        QUOTED.captures_iter(listed.as_str()).any(|each| page.ends_with(&format!(".{}", &each[1])))
    }
}
