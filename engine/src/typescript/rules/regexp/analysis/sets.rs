//! What `toUnicodeSet` of regexp-ast-analysis gives the rules of a `v` class: its characters and strings, for
//! emptiness, overlap and inclusion. With `i` every set is kept case folded, characters and strings alike, and a
//! complement is taken among the folded characters, which is how the `v` flag folds a class.
use super::Flags;
use crate::typescript::js_regex::characters::{canonical, is_digit, is_space, is_word};
use crate::typescript::js_regex::sets::SURROGATE_PROPERTIES;
use crate::typescript::rules::regexp::ast::{Id, Kind, Pattern, SetKind};
use crate::typescript::unicode::Property;
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, LazyLock, Mutex};

const WORDS: usize = 0x110000 / 64;

/// Characters as one bit per code point.
#[derive(Clone, PartialEq)]
struct Bits(Vec<u64>);

impl Bits {
    fn empty() -> Bits {
        Bits(vec![0; WORDS])
    }

    fn set(&mut self, code: u32) {
        self.0[code as usize / 64] |= 1 << (code % 64);
    }

    fn has(&self, code: u32) -> bool {
        self.0[code as usize / 64] & (1 << (code % 64)) != 0
    }

    fn of(test: impl Fn(u32) -> bool) -> Bits {
        let mut bits = Bits::empty();
        (0..0x110000).filter(|code| test(*code)).for_each(|code| bits.set(code));
        bits
    }

    fn zip(&self, other: &Bits, combine: impl Fn(u64, u64) -> u64) -> Bits {
        Bits(self.0.iter().zip(&other.0).map(|(one, two)| combine(*one, *two)).collect())
    }

    fn is_empty(&self) -> bool {
        self.0.iter().all(|word| *word == 0)
    }

    fn codes(&self) -> impl Iterator<Item = u32> + '_ {
        (0..0x110000).filter(|code| self.has(*code))
    }
}

/// A unicode set: its characters and its strings of other lengths than one.
#[derive(Clone, PartialEq)]
pub struct UnicodeSet {
    chars: Bits,
    strings: BTreeSet<Vec<u32>>,
}

impl UnicodeSet {
    pub fn is_disjoint_with(&self, other: &UnicodeSet) -> bool {
        self.chars.zip(&other.chars, |one, two| one & two).is_empty() && self.strings.is_disjoint(&other.strings)
    }

    pub fn is_subset_of(&self, other: &UnicodeSet) -> bool {
        self.chars.zip(&other.chars, |one, two| one & !two).is_empty() && self.strings.is_subset(&other.strings)
    }

    fn intersect(&self, other: &UnicodeSet) -> UnicodeSet {
        UnicodeSet { chars: self.chars.zip(&other.chars, |one, two| one & two), strings: self.strings.intersection(&other.strings).cloned().collect() }
    }

    fn without(&self, other: &UnicodeSet) -> UnicodeSet {
        UnicodeSet { chars: self.chars.zip(&other.chars, |one, two| one & !two), strings: self.strings.difference(&other.strings).cloned().collect() }
    }

    fn union(&mut self, other: &UnicodeSet) {
        self.chars = self.chars.zip(&other.chars, |one, two| one | two);
        self.strings.extend(other.strings.iter().cloned());
    }
}

/// The folded characters, the universe of a complement under `i`.
static FOLDED: LazyLock<Bits> = LazyLock::new(|| Bits::of(|code| canonical(code, true) == code));
static PROPERTIES: LazyLock<Mutex<HashMap<String, Arc<Bits>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn property_bits(spec: &str) -> Option<Arc<Bits>> {
    if let Some(known) = PROPERTIES.lock().ok()?.get(spec) {
        return Some(known.clone());
    }
    let property = Property::named(spec)?;
    let surrogates = SURROGATE_PROPERTIES.contains(&spec);
    let bits = Arc::new(Bits::of(|code| char::from_u32(code).map_or(surrogates, |character| property.contains(character))));
    PROPERTIES.lock().ok()?.insert(spec.to_string(), bits.clone());
    Some(bits)
}

struct Builder<'p> {
    pattern: &'p Pattern,
    fold: bool,
}

impl Builder<'_> {
    fn folded(&self, chars: Bits) -> Bits {
        if !self.fold {
            return chars;
        }
        let mut folded = Bits::empty();
        chars.codes().for_each(|code| folded.set(canonical(code, true)));
        folded
    }

    fn complement(&self, chars: &Bits) -> Bits {
        let all = if self.fold { FOLDED.clone() } else { Bits::of(|_| true) };
        all.zip(chars, |one, two| one & !two)
    }

    fn chars(&self, chars: Bits, negate: bool) -> UnicodeSet {
        let folded = self.folded(chars);
        let chars = if negate { self.complement(&folded) } else { folded };
        UnicodeSet { chars, strings: BTreeSet::new() }
    }

    fn string(&self, codes: Vec<u32>) -> UnicodeSet {
        let codes: Vec<u32> = codes.into_iter().map(|code| if self.fold { canonical(code, true) } else { code }).collect();
        let mut set = UnicodeSet { chars: Bits::empty(), strings: BTreeSet::new() };
        match codes.as_slice() {
            [single] => set.chars.set(*single),
            _ => {
                set.strings.insert(codes);
            }
        }
        set
    }

    /// The set of an element, `None` for a property of strings, whose sequences the engine does not hold.
    fn set(&self, id: Id) -> Option<UnicodeSet> {
        let node = self.pattern.node(id);
        let child = |index: usize| self.set(node.children[index]);
        Some(match node.kind {
            Kind::Character => self.string(vec![node.value]),
            Kind::CharacterClassRange => {
                let (low, high) = (self.pattern.node(node.children[0]).value, self.pattern.node(node.children[1]).value);
                self.chars(Bits::of(|code| (low..=high).contains(&code)), false)
            }
            Kind::CharacterSet(SetKind::Digit) => self.chars(Bits::of(is_digit), node.negate),
            Kind::CharacterSet(SetKind::Space) => self.chars(Bits::of(is_space), node.negate),
            Kind::CharacterSet(SetKind::Word) => self.chars(Bits::of(|code| is_word(code, self.fold)), node.negate),
            Kind::CharacterSet(SetKind::Property) if !node.strings => {
                let (name, value) = node.property.as_ref()?;
                let spec = value.as_ref().map_or_else(|| name.clone(), |value| format!("{name}={value}"));
                self.chars((*property_bits(&spec)?).clone(), node.negate)
            }
            Kind::StringAlternative => {
                self.string(node.children.iter().map(|at| self.pattern.node(*at).value).collect())
            }
            Kind::CharacterClass | Kind::ClassStringDisjunction => {
                let mut union = UnicodeSet { chars: Bits::empty(), strings: BTreeSet::new() };
                for at in &node.children {
                    union.union(&self.set(*at)?);
                }
                if node.negate {
                    return Some(UnicodeSet { chars: self.complement(&union.chars), strings: BTreeSet::new() });
                }
                union
            }
            Kind::ExpressionCharacterClass => {
                let inner = child(0)?;
                if node.negate { UnicodeSet { chars: self.complement(&inner.chars), strings: BTreeSet::new() } } else { inner }
            }
            Kind::ClassIntersection => child(0)?.intersect(&child(1)?),
            Kind::ClassSubtraction => child(0)?.without(&child(1)?),
            _ => return None,
        })
    }
}

/// `toUnicodeSet` of an element of a `v` class.
pub fn unicode_set(pattern: &Pattern, id: Id, flags: Flags) -> Option<UnicodeSet> {
    Builder { pattern, fold: flags.ignore_case }.set(id)
}

/// Whether the operation's set holds the empty string and nothing else: its length range is zero to zero.
pub fn only_empty_string(pattern: &Pattern, id: Id, flags: Flags) -> bool {
    unicode_set(pattern, id, flags).is_some_and(|set| set.chars.is_empty() && set.strings.len() == 1 && set.strings.contains(&Vec::new()))
}
