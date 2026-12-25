//! The optional inputs of `no-singular-and-plural-prop`: members of input types, optional parameters of exported
//! functions and optional entries of schema objects, and the plural names an input may also be given by.
pub mod exported_functions;
pub mod schema_entries;
pub mod type_members;

use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

/// One input: the node a finding points at, the text of its type or schema, and of its element when it is a list.
#[derive(Clone)]
pub struct Input<'v> {
    pub node: Node<'v>,
    /// Where a finding starts: typescript-estree starts a decorated parameter at its name.
    pub start: u32,
    pub text: String,
    pub element: Option<String>,
}

/// Inputs by name, in the order they were first set; setting a name again keeps its place.
pub type InputSet<'v> = Vec<(String, Input<'v>)>;

pub fn set_input<'v>(inputs: &mut InputSet<'v>, name: String, input: Input<'v>) {
    match inputs.iter_mut().find(|(known, _)| *known == name) {
        Some(entry) => entry.1 = input,
        None => inputs.push((name, input)),
    }
}

const IRREGULAR_PLURALS: [(&str, &[&str]); 15] = [
    ("analysis", &["analyses"]),
    ("axis", &["axes"]),
    ("child", &["children"]),
    ("criterion", &["criteria"]),
    ("foot", &["feet"]),
    ("index", &["indices", "indexes"]),
    ("leaf", &["leaves"]),
    ("life", &["lives"]),
    ("man", &["men"]),
    ("matrix", &["matrices"]),
    ("mouse", &["mice"]),
    ("person", &["people"]),
    ("tooth", &["teeth"]),
    ("vertex", &["vertices"]),
    ("woman", &["women"]),
];

static LAST_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Z]?[a-z]+$").expect("pattern"));

fn capitalized(word: &str) -> String {
    let mut characters = word.chars();
    characters.next().map_or_else(String::new, |first| {
        format!("{}{}", first.to_uppercase(), characters.as_str())
    })
}

fn irregular_plurals(name: &str) -> Vec<String> {
    let Some(found) = LAST_WORD.find(name) else {
        return Vec::new();
    };
    let (head, word) = (&name[..found.start()], found.as_str());
    let plurals = IRREGULAR_PLURALS
        .iter()
        .find(|(singular, _)| *singular == word.to_lowercase())
        .map_or(&[][..], |(_, plurals)| *plurals);
    let first = &word[..1];
    let upper = first != first.to_lowercase();
    plurals
        .iter()
        .map(|plural| {
            format!(
                "{head}{}",
                if upper {
                    capitalized(plural)
                } else {
                    (*plural).to_string()
                }
            )
        })
        .collect()
}

/// `pluralsOf` of the shared naming helpers.
pub fn plurals_of(name: &str) -> Vec<String> {
    let mut plurals = vec![format!("{name}s"), format!("{name}es")];
    let consonant_y = name.ends_with('y')
        && name
            .chars()
            .rev()
            .nth(1)
            .is_some_and(|before| !"aeiou".contains(before));
    if consonant_y {
        plurals.push(format!("{}ies", &name[..name.len() - 1]));
    }
    for plural in irregular_plurals(name) {
        if !plurals.contains(&plural) {
            plurals.push(plural);
        }
    }
    plurals
}

/// `pluralPairs`: each optional input whose plural is also an optional input that lists the same type.
pub fn plural_pairs<'v>(inputs: &InputSet<'v>) -> Vec<(String, String, Node<'v>, u32)> {
    let mut pairs = Vec::new();
    for (singular, input) in inputs {
        for plural in plurals_of(singular) {
            let entry = inputs.iter().find(|(name, _)| *name == plural).map(|(_, entry)| entry);
            if let Some(entry) = entry.filter(|entry| entry.element.as_deref() == Some(input.text.as_str())) {
                pairs.push((singular.clone(), plural, entry.node, entry.start));
            }
        }
    }
    pairs
}
