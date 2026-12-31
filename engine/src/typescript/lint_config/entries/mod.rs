//! The config ESLint makes of the entries that apply to a file: rules with the options they run with, settings and
//! globals.
pub mod ordered;

use super::matching::Scope;
use crate::engine::collation::locale_compare;
use ordered::{Ordered, Setting};
use rustc_hash::FxHashMap;
use serde::Deserialize;
use serde_json::value::RawValue;
use std::borrow::Cow;

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Entry {
    pub name: Option<String>,
    pub scope: Scope,
    pub rules: Ordered<RuleSetting>,
    pub settings: Option<Setting>,
    pub globals: Ordered<Box<RawValue>>,
    pub no_inline_config: Option<bool>,
    /// The tsconfig files the parser is told to use, and the folder their names start from.
    pub projects: Option<Vec<String>>,
    pub tsconfig_root: Option<String>,
    /// For each plugin name of this entry that means another plugin in another entry: which of them it is here.
    pub plugin_copies: FxHashMap<String, u32>,
    /// Why ESLint takes no file with this entry.
    pub refused: Option<String>,
}

/// What an entry says about a rule: `"error"`, or `["error", {...}]`.
#[derive(Clone, Debug)]
pub struct RuleSetting {
    severity: u8,
    /// The options as JSON; nothing for a setting that is a severity alone, which keeps the options of earlier ones.
    options: Option<String>,
}

impl<'de> Deserialize<'de> for RuleSetting {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = Box::<RawValue>::deserialize(deserializer)?;
        setting_of(raw.get()).map_err(serde::de::Error::custom)
    }
}

fn setting_of(text: &str) -> Result<RuleSetting, String> {
    let parts = match text.starts_with('[') {
        true => serde_json::from_str::<Vec<&RawValue>>(text).map_err(|error| error.to_string())?,
        false => vec![serde_json::from_str::<&RawValue>(text).map_err(|error| error.to_string())?],
    };
    let (severity, options) = parts
        .split_first()
        .ok_or("A rule of the lint config has an empty setting")?;
    let severity = match severity.get() {
        "0" | "\"off\"" => 0,
        "1" | "\"warn\"" => 1,
        "2" | "\"error\"" => 2,
        other => return Err(format!("A rule of the lint config has the severity {other}")),
    };
    let options: Vec<&str> = options.iter().map(|option| option.get()).collect();
    Ok(RuleSetting {
        severity,
        options: (!options.is_empty()).then(|| format!("[{}]", options.join(","))),
    })
}

/// The options rules run with where these are not the written ones: a rule's defaults filled in, or why the rule does
/// not take them.
#[derive(Deserialize, Default)]
pub struct Accepted(FxHashMap<String, Vec<Taken>>);

#[derive(Deserialize)]
struct Taken {
    written: Box<RawValue>,
    #[serde(default)]
    runs: Option<Box<RawValue>>,
    #[serde(default)]
    refused: Option<String>,
}

const NO_OPTIONS: &str = "[]";

impl Accepted {
    fn options<'a>(&'a self, definition: &str, written: &'a str) -> Result<&'a str, String> {
        let taken = self
            .0
            .get(definition)
            .and_then(|all| all.iter().find(|taken| taken.written.get() == written));
        match taken {
            None => Ok(written),
            Some(Taken {
                refused: Some(reason), ..
            }) => Err(reason.clone()),
            Some(Taken { runs, .. }) => Ok(runs.as_ref().map_or(written, |runs| runs.get())),
        }
    }
}

pub struct Merged {
    /// The rules that are on, by name, each with its `[severity, ...options]`.
    pub rules: Ordered<Box<RawValue>>,
    pub globals: Ordered<&'static str>,
    pub settings: Setting,
    pub no_inline_config: bool,
    /// The folder and the name of each tsconfig file.
    pub projects: Vec<(String, String)>,
    pub copies: Copies,
}

/// Which plugin each ambiguous name stands for.
#[derive(Default)]
pub struct Copies(FxHashMap<String, u32>);

impl Copies {
    fn add(&mut self, entry: &Entry) -> Result<(), String> {
        for (plugin, copy) in &entry.plugin_copies {
            if self.0.insert(plugin.clone(), *copy).is_some_and(|known| known != *copy) {
                let name = entry.name.as_ref();
                let name = name.map_or("(unnamed)".to_string(), |name| format!("\"{name}\""));
                return Err(format!(
                    "Config {name}: Key \"plugins\": Cannot redefine plugin \"{plugin}\"."
                ));
            }
        }
        Ok(())
    }

    /// The name the config gives a rule's definition: the rule's own, with the copy of its plugin where there are more.
    pub fn defined_as<'a>(&self, rule: &'a str) -> Cow<'a, str> {
        let plugin = rule.rsplit_once('/').map_or("@", |(plugin, _)| plugin);
        match self.0.get(plugin) {
            Some(copy) => Cow::Owned(format!("{rule}#{copy}")),
            None => Cow::Borrowed(rule),
        }
    }
}

pub fn merged<'a>(entries: impl Iterator<Item = &'a Entry>, accepted: &Accepted) -> Result<Merged, String> {
    let mut rules: FxHashMap<&str, RuleSetting> = FxHashMap::default();
    let mut globals: Ordered<&'static str> = Ordered::default();
    let mut settings = Setting::default();
    let mut no_inline_config = false;
    let (mut projects, mut tsconfig_root) = (None, None);
    let mut copies = Copies::default();
    for entry in entries {
        if let Some(reason) = &entry.refused {
            return Err(reason.clone());
        }
        copies.add(entry)?;
        for (rule, setting) in &entry.rules.0 {
            let known = rules.entry(rule).or_insert_with(|| setting.clone());
            known.severity = setting.severity;
            if setting.options.is_some() {
                known.options.clone_from(&setting.options);
            }
        }
        for (name, access) in &entry.globals.0 {
            globals.set(name, access_of(access.get()));
        }
        if let Some(later) = &entry.settings {
            settings.merge(later);
        }
        no_inline_config = entry.no_inline_config.unwrap_or(no_inline_config);
        projects = entry.projects.as_ref().or(projects);
        tsconfig_root = entry.tsconfig_root.as_ref().or(tsconfig_root);
    }
    globals.0.sort_by(|left, right| locale_compare(&left.0, &right.0));
    Ok(Merged {
        rules: rules_that_are_on(rules, accepted, &copies)?,
        globals,
        settings,
        no_inline_config,
        projects: tsconfig_root
            .iter()
            .flat_map(|root| {
                projects
                    .into_iter()
                    .flatten()
                    .map(|name| (root.to_string(), name.clone()))
            })
            .collect(),
        copies,
    })
}

fn rules_that_are_on(
    rules: FxHashMap<&str, RuleSetting>,
    accepted: &Accepted,
    copies: &Copies,
) -> Result<Ordered<Box<RawValue>>, String> {
    let mut on: Vec<(&str, RuleSetting)> = rules.into_iter().filter(|(_, setting)| setting.severity != 0).collect();
    on.sort_by(|left, right| locale_compare(left.0, right.0).then_with(|| left.0.cmp(right.0)));
    let rules = on.into_iter().map(|(rule, setting)| {
        let written = setting.options.as_deref().unwrap_or(NO_OPTIONS);
        let options = accepted.options(&copies.defined_as(rule), written)?;
        let separator = if options == NO_OPTIONS { "" } else { "," };
        let text = format!("[{}{separator}{}", setting.severity, &options[1..]);
        Ok((
            rule.to_string(),
            RawValue::from_string(text).map_err(|error| error.to_string())?,
        ))
    });
    rules.collect::<Result<Vec<_>, String>>().map(Ordered)
}

fn access_of(value: &str) -> &'static str {
    match value {
        "true" | "\"writable\"" | "\"writeable\"" => "writable",
        "\"off\"" => "off",
        _ => "readonly",
    }
}
