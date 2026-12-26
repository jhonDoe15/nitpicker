//! Tables of two forms that give the same answer, the second one cheaper, with what must hold for each part of the
//! first form. A table is data: one JSON file per language, whose forms are patterns of that language with `$NAME`
//! holes, as custom rules write them. The rules of a language bring the names of the conditions they can check.
//! The format is described in `docs/internals/engine/typescript.md`.
#[cfg(test)]
mod tests;

use crate::custom::matcher::metavariables;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, HashSet};

pub const TYPESCRIPT: &str = include_str!("typescript.json");
pub const RUST: &str = include_str!("rust.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields, bound = "C: DeserializeOwned")]
struct Table<C> {
    pairs: Vec<Pair<C>>,
}

/// Two forms with the same answer. `C` is the language's own enum of conditions, so a name it does not know is an
/// error when the table is read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, bound = "C: DeserializeOwned")]
pub struct Pair<C> {
    pub id: String,
    pub rule: String,
    pub forms: Vec<Form>,
    #[serde(rename = "where")]
    pub conditions: BTreeMap<String, Vec<C>>,
    #[serde(default)]
    pub place: Place,
    pub cost: Costs,
    pub message: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Form {
    pub slow: String,
    pub fast: String,
}

/// Where the slower form costs enough to report.
#[derive(Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Place {
    #[default]
    Anywhere,
    /// In the body of a loop, or in a callback that runs per element.
    Repeated,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Costs {
    slow: Cost,
    fast: Cost,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Cost {
    lists: u8,
    reads: Reads,
}

/// How many elements a form reads, fewest first.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
enum Reads {
    One,
    UntilAnswer,
    All,
    /// Again for both sides of every comparison of a sort.
    EveryComparison,
}

impl Costs {
    fn is_cheaper(&self) -> bool {
        let (slow, fast) = (self.slow, self.fast);
        fast.lists <= slow.lists && fast.reads <= slow.reads && (fast.lists < slow.lists || fast.reads < slow.reads)
    }
}

fn holes(form: &str) -> HashSet<String> {
    metavariables::captured(form).into_iter().collect()
}

fn problem_of<C>(pair: &Pair<C>) -> Option<String> {
    let known: HashSet<String> = pair
        .conditions
        .keys()
        .filter_map(|hole| metavariables::name(hole))
        .map(str::to_string)
        .collect();
    if known.len() != pair.conditions.len() {
        return Some("a key of `where` is not a hole such as $LIST".into());
    }
    if pair.forms.is_empty() {
        return Some("it has no forms".into());
    }
    if !pair.cost.is_cheaper() {
        return Some("the second form is not cheaper".into());
    }
    for form in &pair.forms {
        if holes(&form.slow) != known {
            return Some(format!("`where` must name exactly the holes of `{}`", form.slow));
        }
        if !holes(&form.fast).is_subset(&known) {
            return Some(format!("`{}` has a hole the slower form lacks", form.fast));
        }
    }
    (!holes(&pair.message).is_subset(&known)).then(|| "the message names an unknown hole".into())
}

/// The pairs of a table, or what is wrong with it.
pub fn read<C: DeserializeOwned>(text: &str) -> Result<Vec<Pair<C>>, String> {
    let table: Table<C> = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let mut ids = HashSet::new();
    for pair in &table.pairs {
        if !ids.insert(pair.id.as_str()) {
            return Err(format!("{}: the id is used twice", pair.id));
        }
        if let Some(problem) = problem_of(pair) {
            return Err(format!("{}: {problem}", pair.id));
        }
    }
    Ok(table.pairs)
}
