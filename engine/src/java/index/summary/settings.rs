use super::{Names, Summary, Symbol};
use crate::java::bytecode::annotations::{Annotation, Element};
use crate::java::bytecode::class::{ClassFile, Method};
use std::collections::HashSet;
use std::path::Path;

const CONFIGURATION_PROPERTIES: &str = "Lorg/springframework/boot/context/properties/ConfigurationProperties;";
const JOINED: char = '\u{1}';
const LONGEST_KEY: usize = 200;
const PLACEHOLDERS_ONLY: [&str; 3] = ["properties", "yml", "yaml"];

#[derive(Default)]
pub struct Settings {
    pub bound: Vec<(Symbol, Symbol)>,
    pub keys: HashSet<(Symbol, Symbol)>,
    pub expressions: HashSet<Symbol>,
    pub starts: HashSet<Symbol>,
    reading: Option<Symbol>,
    describing: bool,
}

impl Settings {
    pub fn moved(self, own: &Names, names: &mut Names) -> Settings {
        let mut moved = |symbol: Symbol| names.intern(own.text(symbol));
        Settings {
            bound: self
                .bound
                .into_iter()
                .map(|(name, prefix)| (moved(name), moved(prefix)))
                .collect(),
            keys: self
                .keys
                .into_iter()
                .map(|(class, key)| (moved(class), moved(key)))
                .collect(),
            expressions: self.expressions.into_iter().map(&mut moved).collect(),
            starts: self.starts.into_iter().map(&mut moved).collect(),
            reading: None,
            describing: false,
        }
    }

    pub fn bytes(&self) -> usize {
        (self.bound.len() + self.keys.len()) * size_of::<(Symbol, Symbol)>()
            + (self.expressions.len() + self.starts.len()) * size_of::<Symbol>()
    }
}

pub fn squashed(key: &str) -> String {
    key.chars()
        .filter(|letter| letter.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn prefix(annotations: &[Annotation]) -> Option<&str> {
    let found = annotations
        .iter()
        .find(|annotation| *annotation.desc == *CONFIGURATION_PROPERTIES)?;
    let written = found.values.iter().find_map(|(_, value)| match value {
        Element::Text(text) if !text.is_empty() => Some(&**text),
        _ => None,
    });
    Some(written.unwrap_or_default())
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    let part = |letter: char| letter.is_alphanumeric() || "_-.".contains(letter);
    text.split(move |letter| !part(letter))
        .map(|word| word.trim_matches('.'))
        .filter(|word| !word.is_empty())
}

fn placeholders(text: &str) -> impl Iterator<Item = &str> {
    text.split("${")
        .skip(1)
        .map(|rest| rest.split('}').next().unwrap_or(rest))
}

fn expressions(text: &str) -> impl Iterator<Item = &str> {
    let inside = text
        .split("#{")
        .skip(1)
        .map(|rest| rest.split('}').next().unwrap_or(rest));
    let part = |letter: char| letter.is_alphanumeric() || "_.?()".contains(letter);
    let beans = text
        .split('@')
        .skip(1)
        .map(move |rest| rest.split(move |letter| !part(letter)).next().unwrap_or(rest));
    let names = |letter: char| !(letter.is_alphanumeric() || letter == '_');
    inside
        .chain(beans)
        .flat_map(move |found| found.split(names))
        .filter(|name| !name.is_empty())
}

impl Summary {
    pub(super) fn bound_class(&mut self, class: &ClassFile, name: Symbol) {
        self.settings.reading = Some(name);
        if let Some(prefix) = prefix(&class.visible_annotations) {
            let prefix = self.names.intern(prefix);
            self.settings.bound.push((name, prefix));
        }
    }

    pub(super) fn bound_bean(&mut self, method: &Method) {
        let returned = method
            .desc
            .rsplit_once(")L")
            .and_then(|(_, name)| name.strip_suffix(';'));
        if let (Some(prefix), Some(returned)) = (prefix(&method.visible_annotations), returned) {
            let bound = (self.names.intern(returned), self.names.intern(prefix));
            self.settings.bound.push(bound);
        }
    }

    pub(super) fn describing(&mut self, describing: bool) {
        self.settings.describing = describing;
    }

    pub(super) fn setting_names(&mut self, text: &str) {
        let Some(class) = self.settings.reading.filter(|_| !self.settings.describing) else {
            return;
        };
        let spaced = text.contains(char::is_whitespace);
        self.keys(class, words(text).filter(|word| !spaced || word.contains('.')));
        self.expressions(text);
        let start = text.split(JOINED).next().unwrap_or(text);
        if start.ends_with('.') && start.len() <= LONGEST_KEY && !start.contains(char::is_whitespace) {
            let start = self.names.intern(&squashed(start));
            self.settings.starts.insert(start);
        }
    }

    pub(super) fn resource_settings(&mut self, file: &Path, text: &str) {
        let name = file.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        if name.ends_with("spring-configuration-metadata.json") {
            return;
        }
        let owner = self.names.intern("");
        if PLACEHOLDERS_ONLY.contains(&super::extension(file)) {
            self.keys(owner, placeholders(text).flat_map(words));
        } else {
            self.keys(owner, words(text).filter(|word| word.contains('.')));
        }
        self.expressions(text);
    }

    fn keys<'t>(&mut self, class: Symbol, found: impl Iterator<Item = &'t str>) {
        for word in found.filter(|word| word.len() <= LONGEST_KEY) {
            let key = squashed(word);
            if !key.is_empty() {
                let key = self.names.intern(&key);
                self.settings.keys.insert((class, key));
            }
        }
    }

    fn expressions(&mut self, text: &str) {
        for name in expressions(text).filter(|name| name.len() <= LONGEST_KEY) {
            let name = self.names.intern(name);
            self.settings.expressions.insert(name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_names_an_expression_reads() {
        let found = |text| expressions(text).collect::<Vec<_>>();
        assert_eq!(
            found("#{@shop.retry?.limit} and more.words"),
            ["shop", "retry", "limit", "shop", "retry", "limit"]
        );
        assert_eq!(found("hasRole('A') and @shop.isOpen()"), ["shop", "isOpen"]);
        assert_eq!(found("plain shop.limit"), Vec::<&str>::new());
    }

    #[test]
    fn reads_the_placeholders_of_a_settings_file() {
        let found: Vec<&str> = placeholders("a: ${shop.retry-limit:${LIMIT}}\nshop.other: 3")
            .flat_map(words)
            .collect();
        assert_eq!(found, ["shop.retry-limit", "LIMIT"]);
        assert_eq!(squashed("SHOP_RETRY-limit.Max"), "shopretrylimitmax");
    }
}
