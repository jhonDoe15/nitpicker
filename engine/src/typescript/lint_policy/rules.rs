//! What the rules of the policy's plugins say about themselves: their messages, and whether they ask about types.
use crate::typescript::lint_config::Ordered;
use serde::Deserialize;
use serde_json::value::RawValue;
use std::collections::HashMap;

/// `npm run gen:rules` writes it.
const RULES: &str = include_str!("rules.generated.json");

pub type Rules = Ordered<Box<RawValue>>;

#[derive(Deserialize)]
struct Table {
    /// The rules whose messages name the assertions of a test runner, for the runners with others than Vitest's.
    wording: HashMap<String, HashMap<String, Box<RawValue>>>,
    rules: Rules,
}

/// The rules, in the words of the test runner that the project's policy names.
pub fn rules_for(runner: Option<&str>) -> Result<Rules, serde_json::Error> {
    let Table { mut wording, mut rules } = serde_json::from_str(RULES)?;
    let mut worded = runner.and_then(|runner| wording.remove(runner)).unwrap_or_default();
    for (rule, facts) in &mut rules.0 {
        if let Some(own) = worded.remove(rule) {
            *facts = own;
        }
    }
    Ok(rules)
}
