//! The code of definitions, compared without the words that only their own module's path has.
use super::words::Texts;
use crate::project::facts::Definition;
use rustc_hash::FxHashMap;
use std::rc::Rc;

const MIN_CODE_SIMILARITY: f64 = 0.65;

/// How often each text occurs, by the number of the text.
struct Bag {
    size: usize,
    counts: Vec<(u32, u32)>,
}

impl Bag {
    fn of(mut texts: Vec<u32>) -> Bag {
        texts.sort_unstable();
        Bag {
            size: texts.len(),
            counts: texts
                .chunk_by(u32::eq)
                .map(|same| (same[0], same.len() as u32))
                .collect(),
        }
    }

    fn shared(&self, other: &Bag) -> usize {
        let mut others = other.counts.iter().peekable();
        let mut shared = 0;
        for (text, count) in &self.counts {
            while others.next_if(|(other, _)| other < text).is_some() {}
            if let Some((_, other)) = others.next_if(|(other, _)| other == text) {
                shared += *count.min(other) as usize;
            }
        }
        shared
    }

    fn similarity(&self, other: &Bag) -> f64 {
        (2 * self.shared(other)) as f64 / (self.size + other.size) as f64
    }
}

/// A definition where it stands: the number of its module and its place among the parts of it.
pub type Place = (usize, usize);

/// What is read of each definition and of each two paths, once for all the groups they are compared in.
pub struct Bodies<'m> {
    texts: Texts,
    words: Vec<Vec<u32>>,
    parts: Box<dyn Fn(Place) -> &'m Definition + 'm>,
    tokens: FxHashMap<Place, Rc<Vec<u32>>>,
    bags: FxHashMap<(Place, Vec<u32>), Rc<Bag>>,
}

impl<'m> Bodies<'m> {
    /// `words` has the words of each module's path.
    pub fn new(words: &[Vec<String>], parts: impl Fn(Place) -> &'m Definition + 'm) -> Bodies<'m> {
        let mut texts = Texts::default();
        Bodies {
            words: words
                .iter()
                .map(|words| words.iter().map(|word| texts.text(word)).collect())
                .collect(),
            texts,
            parts: Box::new(parts),
            tokens: FxHashMap::default(),
            bags: FxHashMap::default(),
        }
    }

    fn tokens(&mut self, place: Place) -> Rc<Vec<u32>> {
        if let Some(known) = self.tokens.get(&place) {
            return Rc::clone(known);
        }
        let part = (self.parts)(place);
        let read: Rc<Vec<u32>> = Rc::new(part.tokens.iter().map(|token| self.texts.token(token)).collect());
        self.tokens.insert(place, Rc::clone(&read));
        read
    }

    /// The words of the path of `module` that the path of `other` does not have.
    fn own_words(&self, module: usize, other: usize) -> Vec<u32> {
        let others = &self.words[other];
        let own = self.words[module].iter().filter(|word| !others.contains(word));
        own.copied().collect()
    }

    fn neutral(&mut self, place: Place, own: &[u32]) -> Vec<u32> {
        let tokens = self.tokens(place);
        tokens.iter().map(|token| self.texts.neutral(*token, own)).collect()
    }

    fn bag(&mut self, place: Place, other: Place) -> Rc<Bag> {
        let key = (place, self.own_words(place.0, other.0));
        if let Some(known) = self.bags.get(&key) {
            return Rc::clone(known);
        }
        let bag = Rc::new(Bag::of(self.neutral(place, &key.1)));
        self.bags.insert(key, Rc::clone(&bag));
        bag
    }

    /// Whether two functions or classes have most of their tokens in common, in any order.
    pub fn are_similar(&mut self, left: Place, right: Place) -> bool {
        let (shorter, longer) = {
            let lengths = [left, right].map(|place| (self.parts)(place).tokens.len());
            (lengths[0].min(lengths[1]), lengths[0].max(lengths[1]))
        };
        let bound = (2 * shorter) as f64 / (shorter + longer) as f64;
        bound >= MIN_CODE_SIMILARITY && self.bag(left, right).similarity(&self.bag(right, left)) >= MIN_CODE_SIMILARITY
    }

    /// Whether two types or constants have the same tokens in the same order.
    pub fn are_equal(&mut self, left: Place, right: Place) -> bool {
        if (self.parts)(left).tokens.len() != (self.parts)(right).tokens.len() {
            return false;
        }
        let (left_own, right_own) = (self.own_words(left.0, right.0), self.own_words(right.0, left.0));
        let (left, right) = (self.tokens(left), self.tokens(right));
        left.iter()
            .zip(right.iter())
            .all(|(left, right)| self.texts.neutral(*left, &left_own) == self.texts.neutral(*right, &right_own))
    }
}
