//! Tools beside the bundler that decide which variables browser code gets.
use super::uses;
use serde_json::Value;
use std::path::Path;

/// Frameworks on Vite that also run the code on a server, or that choose their own prefix.
const OTHER_PREFIXES: [&str; 32] = [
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
    "wasp",
    "@redwoodjs/vite",
    "@redwoodjs/core",
    "@quasar/app-vite",
    "one",
    "vxrn",
    "@lazarv/react-server",
];
/// Babel plugins that write variables of their own choosing into the code.
const BABEL_PLUGINS: [&str; 6] = [
    "transform-define",
    "inline-dotenv",
    "transform-inline-environment-variables",
    "react-native-dotenv",
    "dotenv-import",
    "babel-plugin-dotenv",
];
const BABEL_FILES: [&str; 11] = [
    ".babelrc",
    ".babelrc.json",
    ".babelrc.js",
    ".babelrc.cjs",
    ".babelrc.mjs",
    "babel.config.json",
    "babel.config.js",
    "babel.config.cjs",
    "babel.config.mjs",
    "babel.config.ts",
    "package.json",
];

pub fn has_other_prefix(manifest: &Value, config: &str) -> bool {
    let is_imported = |name: &str| ["'", "\""].iter().any(|quote| config.contains(&format!("{quote}{name}/")));
    OTHER_PREFIXES.iter().any(|name| uses(manifest, name) || is_imported(name))
}

/// The page may run with Node: a real `process` with every variable.
pub fn has_node(manifest: &Value) -> bool {
    ["electron", "nw"].iter().any(|name| uses(manifest, name))
}

/// The config is there for the tests or the build of a package. An app that bundles the package has its own rules, and
/// is judged by them. The `main` that `npm init` writes says nothing while its file does not exist.
pub fn is_library(folder: &Path, manifest: &Value, config: &str) -> bool {
    let main = manifest.get("main").and_then(Value::as_str);
    let is_main = main.is_some_and(|main| main != "index.js" || folder.join(main).is_file());
    let is_entered = is_main || ["module", "exports"].iter().any(|field| manifest.get(field).is_some());
    let has_page = folder.join("index.html").is_file() || config.contains(".html");
    !has_page && (is_entered || config.contains("lib:"))
}

/// A Babel config, of its own or inside the bundler's, names a plugin that puts variables in.
pub fn is_filled_by_babel(folder: &Path, config: &str) -> bool {
    let names_plugin = |text: &str| BABEL_PLUGINS.iter().any(|plugin| text.contains(plugin));
    let texts = BABEL_FILES.iter().filter_map(|name| std::fs::read_to_string(folder.join(name)).ok());
    names_plugin(config) || texts.into_iter().any(|text| text.contains("plugins") && names_plugin(&text))
}
