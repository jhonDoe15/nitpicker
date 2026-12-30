//! Which files of the program can name a type, by the words of their text. A file that cannot is never asked of the
//! compiler. Words of comments and strings count too: a file too many costs time, a file too few a finding.
use rustc_hash::{FxHashMap, FxHashSet, FxHasher};
use std::hash::Hasher;

/// The name a module's default export, and what `export =` gives, goes by between files.
const DEFAULT: &str = "default";
const SCRIPTS: [&str; 4] = [".js", ".jsx", ".mjs", ".cjs"];

#[derive(Default)]
pub struct Mentions {
    /// The hash of a word and the number of a file that holds it, in that order.
    words: Vec<(u32, u32)>,
    /// The names a name also goes by after an import or export.
    aliases: FxHashMap<String, FxHashSet<String>>,
    /// Files that may name any type: a script renames what it requires in ways that are not followed here.
    open: Vec<u32>,
}

/// The names a type goes by in the program and the files that hold one of them, by number.
pub struct Named {
    pub names: FxHashSet<String>,
    pub files: Vec<u32>,
}

fn hash(word: &str) -> u32 {
    let mut hasher = FxHasher::default();
    hasher.write(word.as_bytes());
    let full = hasher.finish();
    (full ^ (full >> 32)) as u32
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$' || byte >= 0x80
}

/// A word of a text and what stands between it and the word before.
struct Word<'t> {
    gap: &'t str,
    text: &'t str,
}

fn words(text: &str) -> Vec<Word<'_>> {
    let bytes = text.as_bytes();
    let mut found = Vec::with_capacity(bytes.len() / 8);
    let (mut at, mut last) = (0, 0);
    while at < bytes.len() {
        if !is_word_byte(bytes[at]) {
            at += 1;
            continue;
        }
        let start = at;
        while at < bytes.len() && is_word_byte(bytes[at]) {
            at += 1;
        }
        found.push(Word {
            gap: &text[last..start],
            text: &text[start..at],
        });
        last = at;
    }
    found
}

/// What the import or export statement whose first word this is makes names go by: the name before, the name after.
fn renames<'t>(words: &[Word<'t>]) -> Vec<(&'t str, &'t str)> {
    let mut found = Vec::new();
    let is_import = words[0].text == "import";
    let skipped = |word: &&Word| !["type", DEFAULT, "abstract", "class", "interface"].contains(&word.text);
    if let Some((at, named)) = words.iter().enumerate().skip(1).find(|(_, word)| skipped(word)) {
        let is_plain = words[1..=at].iter().all(|word| word.gap.trim().is_empty());
        let is_default = words[1].text == DEFAULT && is_plain || words[1].gap.trim() == "=";
        if is_import && is_plain {
            found.push((DEFAULT, named.text));
            let is_assigned = words.get(at + 1).is_some_and(|word| word.gap.trim() == "=");
            let path = words[at + 1..].iter().take(if is_assigned { 4 } else { 0 });
            found.extend(path.map(|part| (part.text, named.text)));
        } else if !is_import && is_default {
            found.push((named.text, DEFAULT));
        }
    }
    for at in 1..words.len() {
        if words[at].gap.contains(['}', ';', '(', '=']) {
            break;
        }
        if let ("as", Some(after)) = (words[at].text, words.get(at + 1)) {
            let is_whole = words[at].gap.contains('*');
            found.push((if is_whole { DEFAULT } else { words[at - 1].text }, after.text));
        }
    }
    found
}

impl Mentions {
    /// Reads the files, numbered by their place, with `read`, which gives no text for a file it cannot read.
    pub fn of(files: &[String], read: impl Fn(&str) -> Option<String>) -> Mentions {
        let mut mentions = Mentions::default();
        for (number, file) in files.iter().enumerate() {
            let text = read(file);
            mentions.add(number as u32, file, text.as_deref());
        }
        mentions.words.sort_unstable();
        mentions
    }

    fn add(&mut self, number: u32, file: &str, text: Option<&str>) {
        let Some(text) = text else {
            self.open.push(number);
            return;
        };
        let found = words(text);
        if SCRIPTS.iter().any(|extension| file.ends_with(extension)) {
            self.open
                .extend(found.iter().any(|word| word.text == "extends").then_some(number));
        }
        for at in (0..found.len()).filter(|at| matches!(found[*at].text, "import" | "export")) {
            for (before, after) in renames(&found[at..]) {
                if before != after {
                    self.aliases
                        .entry(before.to_string())
                        .or_default()
                        .insert(after.to_string());
                }
            }
        }
        let distinct: FxHashSet<u32> = found.iter().map(|word| hash(word.text)).collect();
        self.words.extend(distinct.into_iter().map(|word| (word, number)));
    }

    pub fn is_open(&self, file: u32) -> bool {
        self.open.contains(&file)
    }

    pub fn of_name(&self, name: &str) -> Named {
        let mut names = FxHashSet::default();
        let mut pending = vec![name.to_string()];
        while let Some(current) = pending.pop() {
            if names.contains(&current) {
                continue;
            }
            pending.extend(self.aliases.get(&current).into_iter().flatten().cloned());
            names.insert(current);
        }
        let mut files = self.open.clone();
        for wanted in names.iter().map(|name| hash(name)) {
            let first = self.words.partition_point(|(word, _)| *word < wanted);
            let held = self.words[first..].iter().take_while(|(word, _)| *word == wanted);
            files.extend(held.map(|(_, file)| *file));
        }
        files.sort_unstable();
        files.dedup();
        Named { names, files }
    }
}

#[cfg(test)]
mod tests {
    use super::Mentions;

    fn files_naming(name: &str, texts: &[(&str, &str)]) -> Vec<String> {
        let files: Vec<String> = texts.iter().map(|(file, _)| (*file).to_string()).collect();
        let text_of = |file: &str| {
            texts
                .iter()
                .find(|(each, _)| *each == file)
                .map(|(_, text)| (*text).to_string())
        };
        let named = Mentions::of(&files, text_of).of_name(name);
        named
            .files
            .iter()
            .map(|number| files[*number as usize].clone())
            .collect()
    }

    #[test]
    fn finds_the_files_that_hold_the_name() {
        let texts = [
            ("a.ts", "class A implements Store {}"),
            ("b.ts", "class B implements ns.Store<string> {}"),
            ("c.ts", "class C implements Stores {}"),
        ];
        assert_eq!(files_naming("Store", &texts), ["a.ts", "b.ts"]);
    }

    #[test]
    fn follows_a_name_that_a_module_between_changes() {
        let texts = [
            ("a.ts", "export interface Store {}"),
            ("b.ts", "export { Store as Kept } from './a'"),
            ("c.ts", "import { Kept } from './b'; const kept: Kept = {}"),
            ("d.ts", "const other: Other = {}"),
        ];
        assert_eq!(files_naming("Store", &texts), ["a.ts", "b.ts", "c.ts"]);
    }

    #[test]
    fn follows_default_exports_to_whatever_their_importers_call_them() {
        let importer = ("b.ts", "import type Kept from './a'; const kept: Kept = {}");
        for exported in [
            "export default interface Store {}",
            "interface Store {} export default Store",
            "interface Store {} export { Store as default }",
            "class Store {} export = Store",
        ] {
            let texts = [("a.ts", exported), importer, ("c.ts", "const other: Other = {}")];
            assert_eq!(files_naming("Store", &texts), ["a.ts", "b.ts"], "{exported}");
        }
    }

    #[test]
    fn follows_namespace_imports_and_import_assignments() {
        let texts = [
            ("a.ts", "class Store {} export = Store"),
            ("b.ts", "import * as Kept from './a'; class B extends Kept {}"),
            ("c.ts", "import Held = require('./a'); class C extends Held {}"),
            ("d.ts", "export import Short = models.inner.Store"),
            ("e.ts", "class E extends Short {}"),
            ("f.ts", "class F extends Other {}"),
        ];
        assert_eq!(files_naming("Store", &texts), ["a.ts", "b.ts", "c.ts", "d.ts", "e.ts"]);
    }

    #[test]
    fn a_cast_or_a_named_import_changes_no_name() {
        let texts = [
            (
                "a.ts",
                "export default class Store {}; const held = Store as Held; export const a = Store as Other;",
            ),
            ("b.ts", "import { Kept, type Held } from './k'; import('./Other')"),
        ];
        assert_eq!(files_naming("Store", &texts), ["a.ts"]);
    }

    #[test]
    fn scripts_with_a_superclass_may_name_any_type() {
        let texts = [
            (
                "a.cjs",
                "const { Store: Kept } = require('./s'); class A extends Kept {}",
            ),
            ("b.cjs", "const b = 1"),
        ];
        assert_eq!(files_naming("Store", &texts), ["a.cjs"]);
    }

    #[test]
    fn a_file_that_cannot_be_read_may_name_any_type() {
        let mentions = Mentions::of(&["a.ts".to_string()], |_| None);
        assert_eq!(mentions.of_name("Store").files, [0]);
    }
}
