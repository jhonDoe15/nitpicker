//! Which variable names the bundlers replace in browser code.
use super::apps::{App, Bundler};
use regex::Regex;
use std::sync::LazyLock;

pub const PUBLIC: &str = "NEXT_PUBLIC_";
/// Names that a bundler sets itself, that belong to another bundler, that only a test run or a build sets, or
/// that tune logging, where the default does in the browser.
static SET_ELSEWHERE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:NODE_ENV|NEXT_RUNTIME|NEXT_PHASE|NEXT_DEPLOYMENT_ID|TURBOPACK|__.*|VITE_.*|REACT_APP_.*|GATSBY_.*|PUBLIC_.*|[A-Z0-9]+_PUBLIC_.*|(?:.*_)?(?:LOG_LEVEL|DEBUG|VERBOSE)|CI|NODE_TEST.*|VITEST.*|JEST_.*|STORYBOOK.*|CYPRESS.*|PLAYWRIGHT.*|TEST|IS_TEST.*|E2E.*)$",
    )
    .expect("pattern")
});
const VITE_NAMES: [&str; 6] = ["MODE", "BASE_URL", "PROD", "DEV", "SSR", "LEGACY"];

pub fn is_public(name: &str) -> bool {
    name.starts_with(PUBLIC) && name.len() > PUBLIC.len()
}

/// The bundler leaves this variable out of the browser code.
pub fn is_left_out(app: &App, name: &str) -> bool {
    let own = app.bundler == Bundler::Vite && VITE_NAMES.contains(&name);
    let upper = name.chars().all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_');
    let elsewhere = match app.bundler {
        Bundler::Next => SET_ELSEWHERE.is_match(name),
        Bundler::Vite => SET_ELSEWHERE.is_match(name) && !is_public(name),
    };
    upper && !own && !elsewhere && !app.names(name) && !app.is_unreadable()
}
