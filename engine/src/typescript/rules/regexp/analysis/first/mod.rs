//! The first characters an element consumes or a position looks at, `next-char` of regexp-ast-analysis: a
//! `FirstLookChar` is what a lookaround at a position accepts, a `FirstConsumedChar` the characters an element
//! starts with and, when it can be empty, what is looked at after it. `exact` says the set is the actual one rather
//! than a superset.
pub mod after;
pub mod consumed;
pub mod follow;

use super::chars::CharSet;

#[derive(Clone, Debug, PartialEq)]
pub struct FirstLook {
    pub char: CharSet,
    pub exact: bool,
    /// Whether the start or end of the input is accepted too.
    pub edge: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FirstConsumed {
    pub char: CharSet,
    pub exact: bool,
    /// What follows when the element consumes nothing; `None` when it always consumes.
    pub look: Option<FirstLook>,
}

impl FirstConsumed {
    pub fn empty(&self) -> bool {
        self.look.is_some()
    }
}

/// A character set with its exactness, `CharUnion`.
#[derive(Clone)]
struct CharUnion {
    exact: CharSet,
    inexact: CharSet,
}

impl CharUnion {
    fn new(max: u32) -> CharUnion {
        CharUnion {
            exact: CharSet::empty(max),
            inexact: CharSet::empty(max),
        }
    }

    fn add(&mut self, char: &CharSet, exact: bool) {
        if exact {
            self.exact = self.exact.union(char);
        } else {
            self.inexact = self.inexact.union(char);
        }
    }

    fn char(&self) -> CharSet {
        self.exact.union(&self.inexact)
    }

    fn is_exact(&self) -> bool {
        self.exact.is_superset_of(&self.inexact)
    }
}

/// `intersectInexact`.
fn intersect_inexact(left: (&CharSet, bool), right: (&CharSet, bool)) -> (CharSet, bool) {
    let char = left.0.intersect(right.0);
    let exact = (left.1 && right.1) || char.is_empty();
    (char, exact)
}

/// `unionInexact`.
fn union_inexact(left: (&CharSet, bool), right: (&CharSet, bool)) -> (CharSet, bool) {
    let char = left.0.union(right.0);
    let exact = match (left.1, right.1) {
        (true, true) => true,
        (true, false) => left.0.is_superset_of(right.0),
        (false, true) => right.0.is_superset_of(left.0),
        (false, false) => false,
    };
    (char, exact)
}

impl FirstLook {
    /// `FirstLookChars.all`: `(?=)`.
    pub fn all(max: u32) -> FirstLook {
        FirstLook {
            char: CharSet::all(max),
            exact: true,
            edge: true,
        }
    }

    /// `FirstLookChars.toConsumed`.
    pub fn to_consumed(self) -> FirstConsumed {
        let empty = CharSet::empty(self.char.max);
        if !self.edge && self.char.is_empty() {
            return FirstConsumed {
                char: empty,
                exact: true,
                look: None,
            };
        }
        FirstConsumed {
            char: empty,
            exact: true,
            look: Some(self),
        }
    }
}

impl FirstConsumed {
    /// `FirstConsumedChars.emptyConcat`.
    pub fn empty_concat(max: u32) -> FirstConsumed {
        FirstConsumed {
            char: CharSet::empty(max),
            exact: true,
            look: Some(FirstLook::all(max)),
        }
    }

    /// `FirstConsumedChars.toLook`.
    pub fn to_look(&self) -> FirstLook {
        match &self.look {
            Some(look) => {
                let (char, exact) = union_inexact((&self.char, self.exact), (&look.char, look.exact));
                FirstLook {
                    char,
                    exact,
                    edge: look.edge,
                }
            }
            None => FirstLook {
                char: self.char.clone(),
                exact: self.exact,
                edge: false,
            },
        }
    }

    /// `FirstConsumedChars.makeOptional`.
    pub fn optional(&self) -> FirstConsumed {
        FirstConsumed {
            char: self.char.clone(),
            exact: self.exact,
            look: Some(FirstLook::all(self.char.max)),
        }
    }

    /// `FirstConsumedChars.union`.
    pub fn union(items: &[FirstConsumed], max: u32) -> FirstConsumed {
        let mut union = CharUnion::new(max);
        let mut looks = Vec::new();
        for item in items {
            union.add(&item.char, item.exact);
            if let Some(look) = &item.look {
                looks.push(look);
            }
        }
        let look = match looks.as_slice() {
            [] => None,
            [only] => Some((*only).clone()),
            many => {
                let mut joined = CharUnion::new(max);
                for look in many {
                    joined.add(&look.char, look.exact);
                }
                Some(FirstLook {
                    char: joined.char(),
                    exact: joined.is_exact(),
                    edge: many.iter().any(|look| look.edge),
                })
            }
        };
        FirstConsumed {
            char: union.char(),
            exact: union.is_exact(),
            look,
        }
    }

    /// `FirstConsumedChars.concat`, asking for the next item only while every one so far can be empty.
    pub fn concat(mut items: impl FnMut() -> Option<FirstConsumed>, max: u32) -> FirstConsumed {
        let mut union = CharUnion::new(max);
        let mut look = FirstLook::all(max);
        while let Some(item) = items() {
            let (char, exact) = intersect_inexact((&item.char, item.exact), (&look.char, look.exact));
            union.add(&char, exact);
            let Some(item_look) = &item.look else {
                return FirstConsumed {
                    char: union.char(),
                    exact: union.is_exact(),
                    look: None,
                };
            };
            let (char, exact) = intersect_inexact((&look.char, look.exact), (&item_look.char, item_look.exact));
            look = FirstLook {
                char,
                exact,
                edge: look.edge && item_look.edge,
            };
            if !look.edge && look.char.is_empty() {
                return FirstConsumed {
                    char: union.char(),
                    exact: union.is_exact(),
                    look: None,
                };
            }
        }
        FirstConsumed {
            char: union.char(),
            exact: union.is_exact(),
            look: Some(look),
        }
    }
}
