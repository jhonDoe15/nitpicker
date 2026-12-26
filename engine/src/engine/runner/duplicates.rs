//! Runs of the same tokens in two places, found by a rolling hash over windows of tokens.
use super::Duplicate;
use crate::engine::source::Token;
use rayon::prelude::*;
use std::collections::HashMap;

const BASE: u64 = 1_000_003;

type Tokens = (String, Vec<Token>);

/// The hash of each window of a file, with the token it starts at.
fn hashes(tokens: &[Token], window: usize) -> Vec<(u64, u32)> {
    if tokens.len() < window {
        return Vec::new();
    }
    let power = (0..window - 1).fold(1u64, |power, _| power.wrapping_mul(BASE));
    let value = |at: usize| u64::from(tokens[at].kind) + 1;
    let mut hash = (0..window).fold(0u64, |hash, at| hash.wrapping_mul(BASE).wrapping_add(value(at)));
    let mut out = Vec::with_capacity(tokens.len() - window + 1);
    out.push((hash, 0));
    for start in 1..=tokens.len() - window {
        hash = hash
            .wrapping_sub(value(start - 1).wrapping_mul(power))
            .wrapping_mul(BASE)
            .wrapping_add(value(start + window - 1));
        out.push((hash, start as u32));
    }
    out
}

/// A window: the file it is in and the token it starts at.
type Place = (u32, u32);

struct Search<'t> {
    files: &'t [Tokens],
    window: usize,
    /// Up to which token of the second file a pair of files is known to repeat.
    covered: HashMap<(u32, u32), u32>,
    found: Vec<Duplicate>,
}

impl Search<'_> {
    /// Notes the window at `here` as a copy of the one at `earlier`, unless a reported copy already holds it.
    fn compare(&mut self, earlier: Place, here: Place) {
        let end = here.1 + self.window as u32;
        if earlier.0 == here.0 && here.1 < earlier.1 + self.window as u32 {
            return;
        }
        let key = (earlier.0, here.0);
        let is_covered = self.covered.get(&key).is_some_and(|until| here.1 < *until);
        if !is_covered && !self.same(earlier, here) {
            return;
        }
        self.covered.insert(key, end);
        if !is_covered {
            self.found.push(Duplicate {
                tokens: self.window,
                first: self.shown(earlier),
                second: self.shown(here),
            });
        }
    }

    fn tokens(&self, (file, start): Place) -> &[Token] {
        &self.files[file as usize].1[start as usize..start as usize + self.window]
    }

    fn same(&self, one: Place, other: Place) -> bool {
        let pairs = self.tokens(one).iter().zip(self.tokens(other));
        pairs.into_iter().all(|(one, other)| one.kind == other.kind)
    }

    fn shown(&self, place: Place) -> (String, u32) {
        (self.files[place.0 as usize].0.clone(), self.tokens(place)[0].line)
    }
}

pub fn duplicates(files: &[Tokens], window: usize) -> Vec<Duplicate> {
    let hashed: Vec<Vec<(u64, u32)>> = files.par_iter().map(|(_, tokens)| hashes(tokens, window)).collect();
    let mut seen: HashMap<u64, Place> = HashMap::new();
    let mut search = Search {
        files,
        window,
        covered: HashMap::new(),
        found: Vec::new(),
    };
    for (file, hashes) in hashed.iter().enumerate() {
        for &(hash, start) in hashes {
            let here = (file as u32, start);
            let earlier = *seen.entry(hash).or_insert(here);
            if earlier != here {
                search.compare(earlier, here);
            }
        }
    }
    search.found
}
