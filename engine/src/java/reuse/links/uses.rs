//! What a file reads from other files of the project, as the imports of the rules over a whole project.
use super::{Bindings, Index, Target, is_accessed, is_member_separator};
use crate::java::reuse::definitions::lookups::names_of;
use crate::java::tokens::{Kind, Token};
use crate::project::facts::{Import, Name};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

const WHOLE: &str = "*";

type Used<'e> = (Cow<'e, str>, Option<Cow<'e, str>>);

/// The names taken from each file, both in the order they come up.
#[derive(Default)]
struct Uses<'e> {
    places: HashMap<&'e str, usize>,
    found: Vec<(&'e str, Vec<Used<'e>>, HashSet<Used<'e>>)>,
}

impl<'e> Uses<'e> {
    fn add(&mut self, file: &'e str, name: Cow<'e, str>, alias: Option<Cow<'e, str>>) {
        let place = *self.places.entry(file).or_insert_with(|| {
            self.found.push((file, Vec::new(), HashSet::new()));
            self.found.len() - 1
        });
        let alias = alias.filter(|alias| *alias != name);
        let (_, names, seen) = &mut self.found[place];
        if seen.insert((name.clone(), alias.clone())) {
            names.push((name, alias));
        }
    }
}

/// The names of a member chain such as `a.b.c` that starts at `index`.
fn chain_at<'e>(tokens: &[Token<'e>], index: usize) -> Vec<&'e str> {
    let mut chain = vec![tokens[index].text];
    let mut at = index;
    while let (Some(separator), Some(next)) = (tokens.get(at + 1), tokens.get(at + 2))
        && is_member_separator(separator.text)
        && next.kind == Kind::Identifier
    {
        chain.push(next.text);
        at += 2;
    }
    chain
}

struct Reader<'b, 'e> {
    bindings: &'b Bindings<'e>,
    uses: Uses<'e>,
}

impl<'e> Reader<'_, 'e> {
    fn index(&self) -> &'e Index<'e> {
        self.bindings.index
    }

    /// A name written with its package: the longest start of the chain that the project declares.
    fn qualified(&mut self, chain: &[&'e str]) {
        if !self.index().roots.contains(chain[0]) {
            return;
        }
        let lengths = (2..=chain.len()).rev();
        for length in lengths {
            if self.prefix(chain, length) {
                return;
            }
        }
    }

    fn prefix(&mut self, chain: &[&'e str], length: usize) -> bool {
        let (index, module) = (self.index(), self.bindings.entry.module);
        let qualified = chain[..length].join(".");
        let name = chain[length - 1];
        if let Some(file) = index.type_file(&qualified, module) {
            let member = chain.get(length).filter(|member| index.has_member(file, name, member));
            self.uses.add(file, name.into(), Some(qualified.clone().into()));
            if let Some(member) = member {
                let alias = format!("{qualified}.{member}");
                self.uses
                    .add(file, format!("{name}.{member}").into(), Some(alias.into()));
            }
            return true;
        }
        let places = index.top_level(&chain[..length - 1].join("."), name, module);
        for place in &places {
            self.uses.add(place.file, name.into(), Some(qualified.clone().into()));
        }
        !places.is_empty()
    }

    fn bound(&mut self, local: &'e str, target: &Target<'e>, member: Option<&'e str>) {
        self.uses
            .add(target.file, target.name.clone(), target.alias.map(Cow::from));
        let Some(member) = member.filter(|_| target.is_type) else {
            return;
        };
        if self.index().has_member(target.file, &target.name, member) {
            let name = format!("{}.{member}", target.name);
            let alias = format!("{local}.{member}");
            self.uses.add(target.file, name.into(), Some(alias.into()));
        }
    }

    fn token(&mut self, index: usize) {
        let parsed = &self.bindings.entry.parsed;
        let (tokens, token) = (&parsed.tokens, &parsed.tokens[index]);
        if token.kind != Kind::Identifier {
            for local in names_of(token, parsed.kotlin) {
                for target in self.bindings.targets(local).iter() {
                    self.bound(local, target, None);
                }
            }
            return;
        }
        let targets = self.bindings.targets(token.text);
        if is_accessed(tokens, index) {
            for target in targets.iter().filter(|target| !target.is_type) {
                self.bound(token.text, target, None);
            }
            return;
        }
        let chain = chain_at(tokens, index);
        if targets.is_empty() {
            self.qualified(&chain);
        }
        for target in targets.iter() {
            self.bound(token.text, target, chain.get(1).copied());
        }
    }
}

/// One import for each other file that the file reads from.
pub fn imports_of(bindings: &Bindings) -> Vec<Import> {
    let entry = bindings.entry;
    let mut reader = Reader {
        bindings,
        uses: Uses::default(),
    };
    for import in entry.parsed.imports.iter().filter(|import| import.wildcard) {
        if let Some(file) = bindings.index.type_file(&import.path, entry.module) {
            reader.uses.add(file, WHOLE.into(), None);
        }
    }
    for index in entry.parsed.header_end..entry.parsed.tokens.len() {
        reader.token(index);
    }
    let others = reader.uses.found.into_iter().filter(|(file, ..)| *file != entry.file);
    others
        .map(|(file, names, _)| Import {
            from: entry.file.to_string(),
            to: file.to_string(),
            names: names
                .into_iter()
                .map(|(name, alias)| Name {
                    name: name.into_owned(),
                    alias: alias.map(Cow::into_owned),
                })
                .collect(),
            ..Import::default()
        })
        .collect()
}
