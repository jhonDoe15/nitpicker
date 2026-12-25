use crate::helpers::{Index, Row};
use std::collections::{HashMap, HashSet};

pub struct Callers<'i> {
    index: &'i Index,
    spelled: HashMap<String, Vec<usize>>,
}

fn joins(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

fn word_before(text: &str) -> &str {
    let start = text
        .char_indices()
        .rev()
        .take_while(|(_, letter)| joins(*letter))
        .last();
    start.map_or("", |(at, _)| &text[at..])
}

fn calls(text: &str, qualified: bool) -> impl Iterator<Item = String> {
    text.match_indices('(').filter_map(move |(at, _)| {
        let name = word_before(&text[..at]);
        if !qualified {
            return (!name.is_empty()).then(|| name.to_string());
        }
        let rest = text[..at - name.len()].strip_suffix('.')?;
        let owner = word_before(rest);
        (!name.is_empty() && !owner.is_empty()).then(|| format!("{owner}.{name}"))
    })
}

fn mentions(text: &str, call: &str) -> bool {
    text.match_indices(call)
        .any(|(at, _)| !text[..at].chars().next_back().is_some_and(joins))
}

impl<'i> Callers<'i> {
    pub fn of_index(index: &'i Index) -> Self {
        let mut spelled: HashMap<String, Vec<usize>> = HashMap::new();
        for (at, source) in index.sources.iter().enumerate() {
            let found: HashSet<String> = match index.language.as_str() {
                "typescript" => source.origins.values().cloned().collect(),
                language => calls(&source.text, language == "java").collect(),
            };
            found
                .into_iter()
                .for_each(|one| spelled.entry(one).or_default().push(at));
        }
        Callers { index, spelled }
    }

    fn spellings(&self, row: &Row) -> Vec<String> {
        match (self.index.language.as_str(), &row.owner) {
            ("typescript", _) => row
                .exported_as
                .iter()
                .map(|name| format!("{}#{name}", row.file))
                .collect(),
            ("java", Some(owner)) => vec![format!("{}.{}", owner.rsplit('.').next().unwrap_or(owner), row.name)],
            _ => vec![row.name.clone()],
        }
    }

    fn holding(&self, spelled: &str) -> Vec<usize> {
        let plain = self.index.language == "typescript" || spelled.split('.').all(|part| part.chars().all(joins));
        if plain {
            return self.spelled.get(spelled).cloned().unwrap_or_default();
        }
        let call = format!("{spelled}(");
        let sources = self.index.sources.iter().enumerate();
        sources
            .filter(|(_, source)| mentions(&source.text, &call))
            .map(|(at, _)| at)
            .collect()
    }

    pub fn of(&self, row: &Row) -> usize {
        let found: HashSet<usize> = self.spellings(row).iter().flat_map(|one| self.holding(one)).collect();
        found
            .into_iter()
            .filter(|at| self.index.sources[*at].file != row.file)
            .count()
    }
}
