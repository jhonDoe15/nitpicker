//! The script rules of knip, written to `args.json` from the installed knip by
//! `scripts/knip-plugins/write-plugin-table.mts`: each plugin's `args` (by binary), the subcommand lists of the
//! package managers, and digests of the knip sources this port follows, so a knip upgrade shows up as a changed file.
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginArgs {
    pub plugin: String,
    pub positional: bool,
    pub node_import_args: bool,
    pub resolve: Vec<String>,
    pub boolean: Vec<String>,
    pub string: Vec<String>,
    pub alias: Vec<(String, Vec<String>)>,
    pub config: Value,
    pub args: Option<String>,
    pub from_args: Value,
    pub resolve_inputs: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Table {
    pub binaries: BTreeMap<String, PluginArgs>,
    pub manager_commands: BTreeMap<String, Vec<String>>,
    pub sources: BTreeMap<String, String>,
}

pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| serde_json::from_str(include_str!("args.json")).expect("args.json"))
}

pub fn manager_commands(manager: &str) -> &'static [String] {
    table().manager_commands.get(manager).map_or(&[], Vec::as_slice)
}
