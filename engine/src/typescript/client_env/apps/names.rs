use super::{App, Bundler};
use regex::Regex;
use std::sync::LazyLock;

const NEXT: &str = "NEXT_PUBLIC_";
const OTHER_PUBLIC: [&str; 6] = [
    "NEXT_PUBLIC_",
    "REACT_APP_",
    "VITE_",
    "EXPO_PUBLIC_",
    "GATSBY_",
    "PUBLIC_",
];
/// Names that a bundler sets itself, that only a test run or a build sets, or that tune logging, where the default
/// does in the browser.
static SET_ELSEWHERE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(?:NODE_ENV|NEXT_RUNTIME|NEXT_PHASE|NEXT_DEPLOYMENT_ID|TURBOPACK|__.*|(?:.*_)?(?:LOG_LEVEL|DEBUG|VERBOSE)|",
        r"CI|NODE_TEST.*|VITEST.*|JEST_.*|STORYBOOK.*|CYPRESS.*|PLAYWRIGHT.*|TEST|IS_TEST.*|E2E.*)$",
    ))
    .expect("pattern")
});
/// Tools beside Next.js, such as Nx, that put their own public names into browser code.
static OTHER_TOOL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Z0-9]+_PUBLIC_").expect("pattern"));
const VITE_NAMES: [&str; 6] = ["MODE", "BASE_URL", "PROD", "DEV", "SSR", "LEGACY"];
const REACT_SCRIPTS_NAMES: [&str; 6] = [
    "PUBLIC_URL",
    "FAST_REFRESH",
    "WDS_SOCKET_HOST",
    "WDS_SOCKET_PATH",
    "WDS_SOCKET_PORT",
    "NODE_ENV",
];
const OBJECT_MEMBERS: [&str; 4] = ["constructor", "hasOwnProperty", "toString", "valueOf"];

/// How the code reaches the environment.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Source {
    Process,
    ImportMeta,
}

impl App {
    pub fn prefix(&self) -> &str {
        match self.bundler {
            Bundler::Next => NEXT,
            Bundler::Vite => self.settings.prefixes.first().map_or("VITE_", String::as_str),
            Bundler::ReactScripts => "REACT_APP_",
        }
    }

    pub fn is_public(&self, name: &str) -> bool {
        match self.bundler {
            Bundler::Vite if !self.settings.prefixes.is_empty() => self
                .settings
                .prefixes
                .iter()
                .any(|prefix| name.starts_with(prefix.as_str())),
            _ => name.starts_with(self.prefix()) && name.len() > self.prefix().len(),
        }
    }

    /// The bundler leaves this variable out of the browser code.
    pub fn is_left_out(&self, name: &str, source: Source) -> bool {
        let set_by_bundler = match (self.bundler, source) {
            (Bundler::Next, _) => SET_ELSEWHERE.is_match(name) || OTHER_TOOL.is_match(name),
            (Bundler::Vite, Source::ImportMeta) => VITE_NAMES.contains(&name) || SET_ELSEWHERE.is_match(name),
            (Bundler::Vite, Source::Process) => name == "NODE_ENV",
            (Bundler::ReactScripts, _) => REACT_SCRIPTS_NAMES.contains(&name),
        };
        let public = self.is_public(name) && !(self.bundler == Bundler::Vite && source == Source::Process);
        !name.is_empty()
            && !public
            && !set_by_bundler
            && !OBJECT_MEMBERS.contains(&name)
            && !self.settings.provides(name, source)
    }

    /// The name the variable would have if its value may be public.
    pub fn public_name(&self, name: &str) -> String {
        let bare = OTHER_PUBLIC
            .iter()
            .find_map(|prefix| name.strip_prefix(prefix))
            .unwrap_or(name);
        match self.is_public(name) {
            true => name.to_string(),
            false => format!("{}{bare}", self.prefix()),
        }
    }
}
