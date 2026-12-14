//! The plugin table of knip, written to `plugins.json` from the installed knip by
//! `scripts/knip-plugins/write-plugin-table.mts`: what enables each plugin and the file patterns it starts from.
use serde::Deserialize;
use std::sync::OnceLock;

pub const FUNCTION: &str = "<function>";

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Enabler {
    Name(String),
    Pattern { regex: String, flags: String },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plugin {
    pub name: String,
    pub title: String,
    pub enablers: Vec<Enabler>,
    pub enable: String,
    pub config: Vec<String>,
    pub entry: Vec<String>,
    pub production: Vec<String>,
    pub project: Option<Vec<String>>,
    pub package_json_path: Option<String>,
    pub root_only: bool,
    pub resolve_config: bool,
    pub resolve_from_ast: bool,
    pub resolve: bool,
}

pub fn plugins() -> &'static [Plugin] {
    static TABLE: OnceLock<Vec<Plugin>> = OnceLock::new();
    TABLE.get_or_init(|| serde_json::from_str(include_str!("plugins.json")).expect("plugins.json"))
}
