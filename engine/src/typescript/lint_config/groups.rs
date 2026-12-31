//! Which files of a lint get which config: the files with the same rules, globals and settings are one group.
use super::entries::ordered::{Ordered, Setting};
use super::entries::{Accepted, Copies, Entry, Merged, merged};
use super::matching::Matching;
use rustc_hash::{FxHashMap, FxHashSet};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

/// The rules that see an import another way in a file with decorators, where the project emits their metadata.
const DECORATOR_METADATA_RULES: [&str; 1] = ["@typescript-eslint/consistent-type-imports"];

/// A lint config as data: its entries in order, and what the rules it names say about themselves.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LintConfig {
    entries: Vec<Entry>,
    accepted: Accepted,
    rules: FxHashMap<String, Definition>,
    /// The tsconfig files that emit decorator metadata, each as the folder and the name an entry gives.
    #[serde(default)]
    metadata_projects: FxHashSet<(String, String)>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Definition {
    #[serde(default)]
    needs_types: bool,
    messages: Option<Box<RawValue>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    groups: Vec<Group>,
    no_inline_config: Vec<String>,
    typed_plugin_rules: Vec<String>,
    rule_messages: Ordered<Box<RawValue>>,
}

#[derive(Serialize)]
struct Group {
    files: Vec<String>,
    #[serde(flatten)]
    settings: GroupSettings,
}

#[derive(Serialize, Clone)]
struct GroupSettings {
    rules: Ordered<Box<RawValue>>,
    globals: Ordered<&'static str>,
    settings: Setting,
}

/// What the files with the same entries share.
struct Known {
    plain: Keyed,
    /// For a file with decorators; nothing where decorators change nothing.
    decorated: Option<Keyed>,
    no_inline_config: bool,
}

struct Keyed {
    settings: GroupSettings,
    key: String,
}

struct Grouping<'a> {
    config: &'a LintConfig,
    plan: Plan,
    groups: FxHashMap<String, usize>,
    described: FxHashSet<String>,
}

/// The plan of a lint. `is_decorated` answers whether a file has a decorator, and is asked only where it matters.
pub fn planned(
    config: &LintConfig,
    files: impl IntoIterator<Item = String>,
    is_decorated: impl Fn(&str) -> Result<bool, String>,
) -> Result<Plan, String> {
    let mut matching = Matching::new(config.entries.iter().map(|entry| &entry.scope))?;
    let mut known: FxHashMap<Vec<usize>, Known> = FxHashMap::default();
    let mut grouping = Grouping {
        config,
        plan: Plan {
            groups: Vec::new(),
            no_inline_config: Vec::new(),
            typed_plugin_rules: Vec::new(),
            rule_messages: Ordered::default(),
        },
        groups: FxHashMap::default(),
        described: FxHashSet::default(),
    };
    for file in files {
        let Some(entries) = matching.entries_of(&file)? else {
            continue;
        };
        if !known.contains_key(&entries) {
            let shared = grouping.known(&entries)?;
            known.insert(entries.clone(), shared);
        }
        let shared = &known[&entries];
        let settings = match &shared.decorated {
            Some(decorated) if is_decorated(&file)? => decorated,
            _ => &shared.plain,
        };
        grouping.add(file, settings, shared.no_inline_config);
    }
    Ok(grouping.plan)
}

fn keyed(settings: GroupSettings) -> Result<Keyed, String> {
    let key = serde_json::to_string(&settings).map_err(|error| error.to_string())?;
    Ok(Keyed { settings, key })
}

fn without_metadata_rules(settings: &GroupSettings) -> GroupSettings {
    let mut settings = settings.clone();
    settings
        .rules
        .0
        .retain(|(rule, _)| !DECORATOR_METADATA_RULES.contains(&rule.as_str()));
    settings
}

impl Grouping<'_> {
    fn known(&mut self, entries: &[usize]) -> Result<Known, String> {
        let config = self.config;
        let merged = merged(entries.iter().map(|&at| &config.entries[at]), &config.accepted)?;
        self.describe(&merged.rules, &merged.copies)?;
        let emits_metadata = merged
            .projects
            .iter()
            .any(|project| config.metadata_projects.contains(project));
        let Merged {
            rules,
            globals,
            settings,
            no_inline_config,
            ..
        } = merged;
        let has_rule = rules
            .0
            .iter()
            .any(|(rule, _)| DECORATOR_METADATA_RULES.contains(&rule.as_str()));
        let settings = GroupSettings {
            rules,
            globals,
            settings,
        };
        let decorated = (emits_metadata && has_rule).then(|| keyed(without_metadata_rules(&settings)));
        Ok(Known {
            decorated: decorated.transpose()?,
            plain: keyed(settings)?,
            no_inline_config,
        })
    }

    fn add(&mut self, file: String, keyed: &Keyed, no_inline_config: bool) {
        if no_inline_config {
            self.plan.no_inline_config.push(file.clone());
        }
        let group = *self.groups.entry(keyed.key.clone()).or_insert_with(|| {
            self.plan.groups.push(Group {
                files: Vec::new(),
                settings: keyed.settings.clone(),
            });
            self.plan.groups.len() - 1
        });
        self.plan.groups[group].files.push(file);
    }

    fn describe(&mut self, rules: &Ordered<Box<RawValue>>, copies: &Copies) -> Result<(), String> {
        for (rule, _) in &rules.0 {
            let defined_as = copies.defined_as(rule);
            if !self.described.insert(defined_as.to_string()) {
                continue;
            }
            let definition = self.config.rules.get(defined_as.as_ref());
            let definition =
                definition.ok_or_else(|| format!("The lint config turns on {rule}, which no plugin has"))?;
            if definition.needs_types && !self.plan.typed_plugin_rules.contains(rule) {
                self.plan.typed_plugin_rules.push(rule.clone());
            }
            if self.plan.rule_messages.get_mut(rule).is_some() {
                continue;
            }
            let messages = definition.messages.clone();
            let messages = messages.map_or_else(|| RawValue::from_string("{}".into()), Ok);
            let messages = messages.map_err(|error| error.to_string())?;
            self.plan.rule_messages.0.push((rule.clone(), messages));
        }
        Ok(())
    }
}
