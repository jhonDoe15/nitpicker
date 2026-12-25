use super::{App, manifest};
use regex::Regex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

static SCRIPT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?s)<script\b([^>]*)>(.*?)</script>"#).expect("pattern"));
static SOURCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\bsrc\s*=\s*["']([^"']+)["']"#).expect("pattern"));
static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<!--.*?-->").expect("pattern"));
static BUN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\bbun\s+(?:run\s+)?(?:--?[\w=-]+\s+)*(\.?/?[\w./-]+\.[cm]?[jt]sx?)\b").expect("pattern")
});

/// The scripts of `index.html`, and whether a script of it provides `process`.
pub fn page(app: &App) -> (Vec<PathBuf>, bool) {
    let Ok(text) = crate::engine::encoding::read_typescript(app.root.join("index.html")) else {
        return (Vec::new(), false);
    };
    let text = COMMENT.replace_all(&text, "");
    let mut scripts = Vec::new();
    let mut provides_process = false;
    for found in SCRIPT.captures_iter(&text) {
        provides_process |= found[2].contains("process");
        if let Some(source) = SOURCE.captures(&found[1]) {
            let relative = source[1].trim_start_matches('.').trim_start_matches('/');
            scripts.push(app.root.join(relative));
        }
    }
    (scripts, provides_process)
}

/// The server files that Bun runs, which read every variable.
pub fn bun_servers(app: &App) -> Vec<PathBuf> {
    let scripts = manifest(&app.root).and_then(|manifest| manifest.get("scripts").map(ToString::to_string));
    let scripts = scripts.unwrap_or_default();
    BUN.captures_iter(&scripts)
        .map(|found| app.root.join(found[1].trim_start_matches("./")))
        .collect()
}

/// Which packages say that an unused module of them can be dropped, by folder.
#[derive(Default)]
pub struct Packages(Mutex<HashMap<PathBuf, bool>>);

impl Packages {
    fn drops_unused(&self, folder: &Path) -> bool {
        if let Some(known) = self.0.lock().expect("lock").get(folder) {
            return *known;
        }
        let found = match manifest(folder) {
            Some(manifest) => match manifest.get("sideEffects") {
                Some(serde_json::Value::Bool(kept)) => !kept,
                Some(serde_json::Value::Array(_)) => true,
                _ => false,
            },
            None => folder.parent().is_some_and(|parent| self.drops_unused(parent)),
        };
        self.0.lock().expect("lock").insert(folder.to_path_buf(), found);
        found
    }

    pub fn is_droppable(&self, file: &Path) -> bool {
        file.parent().is_some_and(|folder| self.drops_unused(folder))
    }
}
