//! refa's `JS.parseUnicodeSet` of a class element (`toUnicodeSet` of regexp-ast-analysis): `createCharSet` folds
//! single characters and, once a range holds a cased character, the whole set; predefined sets come as the
//! environment holds them. `None` where refa throws: an unknown property, or a property of strings.
use super::CharSet;
use super::env::{self, Env};
use super::tables;
use super::unicode_set::UnicodeSet;
use crate::typescript::rules::regexp::analysis::Flags;
use crate::typescript::rules::regexp::ast::{Id, Kind, Pattern, SetKind};

/// The pieces `createCharSet` takes.
enum Item {
    Char(u32),
    Range(u32, u32),
    Set(Id),
}

struct Builder<'p> {
    pattern: &'p Pattern,
    flags: Flags,
    env: &'static Env,
}

impl Builder<'_> {
    /// `createCharSet`.
    fn create(&self, items: &[Item]) -> Option<CharSet> {
        let folding = self.env.folding;
        let mut ranges: Vec<(u32, u32)> = Vec::new();
        let mut folded_whole = false;
        let single = |code: u32, ranges: &mut Vec<(u32, u32)>, folded_whole: bool| match folding
            .filter(|_| !folded_whole)
            .and_then(|folding| folding.orbit(code))
        {
            Some(orbit) => ranges.extend(orbit.iter().map(|code| (*code, *code))),
            None => ranges.push((code, code)),
        };
        for item in items {
            match item {
                Item::Char(code) => single(*code, &mut ranges, folded_whole),
                Item::Set(id) => {
                    let set = self.predefined(*id)?;
                    if set.is_all() {
                        return Some(set);
                    }
                    ranges.extend(set.ranges);
                }
                Item::Range(low, high) if low == high => single(*low, &mut ranges, folded_whole),
                Item::Range(low, high) => {
                    if let Some(folding) = folding.filter(|_| !folded_whole) {
                        folded_whole = !folding
                            .varying
                            .is_disjoint_with(&CharSet::of(self.env.max, [(*low, *high)]));
                    }
                    ranges.push((*low, *high));
                }
            }
        }
        let set = CharSet::of(self.env.max, ranges);
        Some(match folding {
            Some(folding) if folded_whole => folding.with_variants(&set),
            _ => set,
        })
    }

    /// A `CharacterSet` in the environment: `.`, `\d`, `\s`, `\w` or a property.
    fn predefined(&self, id: Id) -> Option<CharSet> {
        let node = self.pattern.node(id);
        let env = self.env;
        let pick = |set: &CharSet, negated: &CharSet| if node.negate { negated.clone() } else { set.clone() };
        Some(match node.kind {
            Kind::CharacterSet(SetKind::Any) => {
                if self.flags.dot_all {
                    env.all.clone()
                } else {
                    env.non_line_terminator.clone()
                }
            }
            Kind::CharacterSet(SetKind::Digit) => pick(&env.digit, &env.non_digit),
            Kind::CharacterSet(SetKind::Space) => pick(&env.space, &env.non_space),
            Kind::CharacterSet(SetKind::Word) => pick(&env.word, &env.non_word),
            _ => self.property(id)?,
        })
    }

    /// `getCharacterProperty`: with `i`, the property and its complement get their case variants; with `v`, the
    /// complement is taken of the folded property.
    fn property(&self, id: Id) -> Option<CharSet> {
        let node = self.pattern.node(id);
        if node.strings {
            return None;
        }
        let (name, value) = node.property.as_ref()?;
        let set = tables::property(name, value.as_deref())?;
        Some(match self.env.folding {
            Some(folding) if self.flags.unicode_sets => {
                let folded = folding.with_variants(&set);
                if node.negate { folded.negate() } else { folded }
            }
            Some(folding) => folding.with_variants(&if node.negate { set.negate() } else { set }),
            None if node.negate => set.negate(),
            None => set,
        })
    }

    fn item(&self, id: Id) -> Item {
        let node = self.pattern.node(id);
        match node.kind {
            Kind::Character => Item::Char(node.value),
            Kind::CharacterClassRange => Item::Range(
                self.pattern.node(node.children[0]).value,
                self.pattern.node(node.children[1]).value,
            ),
            _ => Item::Set(id),
        }
    }

    /// `JS.parseCharSet` without `v`.
    fn char_set(&self, id: Id) -> Option<CharSet> {
        let node = self.pattern.node(id);
        match node.kind {
            Kind::CharacterClass => {
                let items: Vec<Item> = node.children.iter().map(|child| self.item(*child)).collect();
                let set = self.create(&items)?;
                Some(if node.negate { set.negate() } else { set })
            }
            _ => self.create(&[self.item(id)]),
        }
    }

    /// `JS.parseUnicodeSet` with `v`.
    fn unicode_set(&self, id: Id) -> Option<UnicodeSet> {
        let node = self.pattern.node(id);
        let folding = self.env.folding;
        let chars = |set: CharSet| UnicodeSet::of_chars(set);
        Some(match node.kind {
            Kind::Character | Kind::CharacterClassRange => chars(self.create(&[self.item(id)])?),
            Kind::CharacterSet(_) => chars(self.create(&[Item::Set(id)])?),
            Kind::CharacterClass => {
                let set = match node.children.as_slice() {
                    [] => chars(self.env.empty.clone()),
                    [only] => self.unicode_set(*only)?,
                    elements => {
                        let mut items = Vec::new();
                        let mut others = Vec::new();
                        for element in elements {
                            match self.pattern.node(*element).kind {
                                Kind::Character | Kind::CharacterClassRange => items.push(self.item(*element)),
                                Kind::CharacterSet(_) if !self.pattern.node(*element).strings => {
                                    items.push(Item::Set(*element))
                                }
                                _ => others.push(self.unicode_set(*element)?),
                            }
                        }
                        let created = chars(self.create(&items)?);
                        others.iter().fold(created, |union, other| union.union(other))
                    }
                };
                if node.negate { negated(set)? } else { set }
            }
            Kind::ClassIntersection => self
                .unicode_set(node.children[0])?
                .intersect(&self.unicode_set(node.children[1])?),
            Kind::ClassSubtraction => self
                .unicode_set(node.children[0])?
                .without(&self.unicode_set(node.children[1])?),
            Kind::ExpressionCharacterClass => {
                let set = self.unicode_set(node.children[0])?;
                if node.negate { negated(set)? } else { set }
            }
            Kind::ClassStringDisjunction => {
                let mut singles = Vec::new();
                let mut words = Vec::new();
                for alternative in &node.children {
                    let codes: Vec<u32> = self
                        .pattern
                        .children(*alternative)
                        .iter()
                        .map(|at| self.pattern.node(*at).value)
                        .collect();
                    match codes.as_slice() {
                        [single] => singles.push(Item::Char(*single)),
                        _ => words.push(codes),
                    }
                }
                let mut set = if singles.is_empty() {
                    self.env.empty.clone()
                } else {
                    self.create(&singles)?
                };
                if let Some(folding) = folding {
                    set = folding.with_variants(&set);
                }
                UnicodeSet::with_words(set, words, folding)
            }
            Kind::StringAlternative => {
                let codes: Vec<u32> = node.children.iter().map(|at| self.pattern.node(*at).value).collect();
                match codes.as_slice() {
                    [single] => chars(self.create(&[Item::Char(*single)])?),
                    _ => UnicodeSet::with_words(self.env.empty.clone(), [codes], folding),
                }
            }
            _ => return None,
        })
    }
}

/// A class negated: refa throws when it holds strings.
fn negated(set: UnicodeSet) -> Option<UnicodeSet> {
    set.words.is_empty().then(|| UnicodeSet::of_chars(set.chars.negate()))
}

/// `toUnicodeSet` of a character element.
pub fn unicode_set(pattern: &Pattern, id: Id, flags: Flags) -> Option<UnicodeSet> {
    let builder = Builder {
        pattern,
        flags,
        env: env::of(flags.unicode || flags.unicode_sets, flags.ignore_case),
    };
    if flags.unicode_sets {
        return builder.unicode_set(id);
    }
    builder.char_set(id).map(UnicodeSet::of_chars)
}

/// `JS.createCharSet(ranges, flags)`.
pub fn created(ranges: Vec<(u32, u32)>, flags: Flags) -> CharSet {
    let env = env::of(flags.unicode || flags.unicode_sets, flags.ignore_case);
    let pattern = Pattern {
        nodes: Vec::new(),
        units: Vec::new(),
    };
    let builder = Builder {
        pattern: &pattern,
        flags,
        env,
    };
    let items: Vec<Item> = ranges.into_iter().map(|(low, high)| Item::Range(low, high)).collect();
    builder.create(&items).unwrap_or_else(|| env.empty.clone())
}
