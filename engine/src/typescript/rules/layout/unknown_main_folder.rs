//! `no-unknown-main-folder`: under `<source root>/main/` only features/, shared/, the composition root and its root
//! files; in a feature only domain/, adapters/ (ui/ in a React project) and its index file.
use crate::typescript::rules::Context;
use crate::typescript::rules::comments::api_node::token_after;
use regex::Regex;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::LazyLock;

const RULE: &str = "no-unknown-main-folder";
const FEATURES: &str = "features";
const ALLOWED_FOLDERS: [&str; 3] = ["features", "shared", "composition-root"];
const REACT_UI_FOLDERS: [&str; 11] = [
    "ui",
    "components",
    "pages",
    "app",
    "routes",
    "views",
    "layouts",
    "screens",
    "hooks",
    "styles",
    "assets",
];
const FEATURE_FOLDERS: [&str; 2] = ["domain", "adapters"];
const UI: &str = " (and ui/ for components in a React project)";
/// `.` of a JavaScript pattern: any character but a line terminator.
const ANY: &str = r"[^\n\r\x{2028}\x{2029}]";

static ROOT_FILE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:main|server|composition-root|index)\.[cm]?[jt]sx?$").expect("pattern"));
static REACT_ROOT_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^App\.[jt]sx$").expect("pattern"));
static FEATURE_INDEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^index\.[cm]?[jt]sx?$").expect("pattern"));
static FEATURE_ENTRY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^/]+/([^/]+)(/?)").expect("pattern"));

struct Place {
    folder: String,
    separator: String,
    entry: Option<String>,
    entry_separator: String,
}

thread_local! {
    static PATTERNS: RefCell<HashMap<Vec<String>, Option<Regex>>> = RefCell::new(HashMap::new());
}

fn main_pattern(roots: &[String]) -> Option<Regex> {
    PATTERNS.with_borrow_mut(|known| {
        if let Some(pattern) = known.get(roots) {
            return pattern.clone();
        }
        let alternatives: Vec<String> = roots.iter().map(|root| regex::escape(root)).collect();
        let pattern = Regex::new(&format!(
            "(?:^|/)(?:{})/main/([^/]+)(/?)({ANY}*)$",
            alternatives.join("|")
        ))
        .ok();
        known.insert(roots.to_vec(), pattern.clone());
        pattern
    })
}

fn place_of(filename: &str, roots: &[String]) -> Option<Place> {
    if !filename.contains("/main/") {
        return None;
    }
    let main = main_pattern(roots)?;
    let captures = main.captures(filename)?;
    let folder = captures.get(1)?.as_str().to_string();
    let separator = captures.get(2).map_or("", |found| found.as_str()).to_string();
    let rest = captures.get(3).map_or("", |found| found.as_str());
    let entry = if folder == FEATURES {
        FEATURE_ENTRY.captures(rest)
    } else {
        None
    };
    let entry_separator = entry
        .as_ref()
        .and_then(|found| found.get(2))
        .map_or("", |found| found.as_str())
        .to_string();
    let entry = entry
        .and_then(|found| found.get(1))
        .map(|found| found.as_str().to_string());
    Some(Place {
        folder,
        separator,
        entry,
        entry_separator,
    })
}

fn main_folder_problem(place: &Place, react: bool) -> Option<&'static str> {
    if place.separator == "/" {
        let allowed = ALLOWED_FOLDERS.contains(&place.folder.as_str())
            || (react && REACT_UI_FOLDERS.contains(&place.folder.as_str()));
        return (!allowed).then_some("unknownFolder");
    }
    let allowed = ROOT_FILE.is_match(&place.folder) || (react && REACT_ROOT_FILE.is_match(&place.folder));
    (!allowed).then_some("looseFile")
}

fn feature_problem(place: &Place, react: bool) -> Option<&'static str> {
    let entry = place.entry.as_deref()?;
    if place.entry_separator == "/" {
        let allowed = FEATURE_FOLDERS.contains(&entry) || (react && entry == "ui");
        return (!allowed).then_some("unknownFeatureFolder");
    }
    (!FEATURE_INDEX.is_match(entry)).then_some("looseFeatureFile")
}

fn message(id: &str, folder: &str) -> String {
    match id {
        "looseFile" => format!(
            "'{folder}' sits directly in src/main/, which holds only features/, shared/ and the composition root (composition-root.ts, main.ts, server.ts) and index.ts. Move it into the feature that uses it, or into shared/ when several features need it. An exception fits only when the file is deliberate."
        ),
        "unknownFolder" => format!(
            "'{folder}/' is not a layer of this layout. Under src/main/ put code in features/<name>/ (domain/ for pure logic, adapters/ for I/O), in shared/ when several features need it, or in the composition root. An exception fits only when this folder is deliberate."
        ),
        "unknownFeatureFolder" => format!(
            "'{folder}/' is not a layer of a feature. A feature holds domain/ for pure logic and adapters/ for I/O{UI}, and its public index.ts. An exception fits only when this folder is deliberate."
        ),
        _ => format!(
            "'{folder}' sits directly in a feature folder, which holds only its public index.ts besides domain/ and adapters/{UI}. Move it into domain/ if it is pure logic or adapters/ if it does I/O. An exception fits only when the file is deliberate."
        ),
    }
}

fn source_roots(context: &Context) -> Vec<String> {
    let given = context
        .setting(&format!("{RULE}.source-roots"))
        .and_then(|roots| serde_json::from_str::<serde_json::Value>(roots).ok());
    let listed = given
        .as_ref()
        .and_then(|roots| roots.as_array())
        .filter(|roots| roots.iter().all(serde_json::Value::is_string));
    match listed {
        Some(roots) => roots
            .iter()
            .filter_map(|root| root.as_str().map(str::to_string))
            .collect(),
        None => vec!["src".to_string()],
    }
}

pub fn check(context: &mut Context) {
    let react = context.setting(&format!("{RULE}.react")) == Some("true");
    let Some(place) = place_of(&context.file.path.replace('\\', "/"), &source_roots(context)) else {
        return;
    };
    let problem = match main_folder_problem(&place, react) {
        Some(id) => Some((id, place.folder.clone())),
        None if place.folder == FEATURES => {
            feature_problem(&place, react).map(|id| (id, place.entry.clone().unwrap_or_default()))
        }
        None => None,
    };
    let Some((id, folder)) = problem else { return };
    let text = context.file.text;
    let after_hashbang = context
        .file
        .program
        .hashbang
        .as_ref()
        .map_or(0, |hashbang| hashbang.span.end);
    let start = token_after(text, &context.file.program.comments, after_hashbang).unwrap_or(text.len() as u32);
    context.report_range(RULE, start, Some(text.len() as u32), message(id, &folder));
}
