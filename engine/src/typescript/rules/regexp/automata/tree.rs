//! refa's RE AST (`Expression`, `Concatenation`, `Alternation`, `Quantifier`, `CharacterClass`, `Assertion`,
//! `Unknown`), each node with the pattern offsets it came from.
use crate::typescript::rules::regexp::analysis::chars::CharSet;
use crate::typescript::rules::regexp::analysis::chars::env::Env;

pub type Span = (u32, u32);

#[derive(Clone, Debug, PartialEq)]
pub struct Concat {
    pub elements: Vec<Element>,
    pub source: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Element {
    Alternation {
        alternatives: Vec<Concat>,
        source: Span,
    },
    Quantifier {
        alternatives: Vec<Concat>,
        min: f64,
        max: f64,
        lazy: bool,
        source: Span,
    },
    Class {
        chars: CharSet,
        source: Span,
    },
    Assertion {
        alternatives: Vec<Concat>,
        behind: bool,
        negate: bool,
        source: Span,
    },
    Unknown {
        id: String,
        source: Span,
    },
}

/// An `Expression`: the alternatives of the parsed element.
#[derive(Clone, Debug, PartialEq)]
pub struct Expression {
    pub alternatives: Vec<Concat>,
    pub source: Span,
}

/// `isPotentiallyEmpty` of refa's ast-analysis.
pub fn is_potentially_empty(alternatives: &[Concat]) -> bool {
    alternatives
        .iter()
        .any(|concat| concat.elements.iter().all(element_is_potentially_empty))
}

fn element_is_potentially_empty(element: &Element) -> bool {
    match element {
        Element::Alternation { alternatives, .. } => is_potentially_empty(alternatives),
        Element::Assertion {
            alternatives, negate, ..
        } => {
            if *negate {
                alternatives.is_empty()
            } else {
                is_potentially_empty(alternatives)
            }
        }
        Element::Class { .. } | Element::Unknown { .. } => false,
        Element::Quantifier { alternatives, min, .. } => *min == 0.0 || is_potentially_empty(alternatives),
    }
}

fn look(negate: bool, behind: bool, chars: &CharSet, source: Span) -> Element {
    let class = Element::Class {
        chars: chars.clone(),
        source,
    };
    Element::Assertion {
        alternatives: vec![Concat {
            elements: vec![class],
            source,
        }],
        behind,
        negate,
        source,
    }
}

/// `createAssertion` of a `^`, `$`, `\b` or `\B`: lookarounds on the characters around the position.
pub fn boundary(kind: Boundary, multiline: bool, env: &Env, source: Span) -> Element {
    match kind {
        Boundary::Start | Boundary::End => {
            let chars = if multiline { &env.non_line_terminator } else { &env.all };
            look(true, kind == Boundary::Start, chars, source)
        }
        Boundary::Word { negate } => {
            let pair = |first: bool, second: bool| Concat {
                elements: vec![
                    look(first, true, &env.word, source),
                    look(second, false, &env.word, source),
                ],
                source,
            };
            Element::Alternation {
                alternatives: vec![pair(!negate, false), pair(negate, true)],
                source,
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Boundary {
    Start,
    End,
    Word { negate: bool },
}

impl Element {
    /// The alternatives of a parent element (`Alternation`, `Quantifier`, `Assertion`).
    pub fn alternatives(&self) -> Option<&Vec<Concat>> {
        match self {
            Element::Alternation { alternatives, .. }
            | Element::Quantifier { alternatives, .. }
            | Element::Assertion { alternatives, .. } => Some(alternatives),
            Element::Class { .. } | Element::Unknown { .. } => None,
        }
    }

    pub fn alternatives_mut(&mut self) -> Option<&mut Vec<Concat>> {
        match self {
            Element::Alternation { alternatives, .. }
            | Element::Quantifier { alternatives, .. }
            | Element::Assertion { alternatives, .. } => Some(alternatives),
            Element::Class { .. } | Element::Unknown { .. } => None,
        }
    }

    pub fn source(&self) -> Span {
        match self {
            Element::Alternation { source, .. }
            | Element::Quantifier { source, .. }
            | Element::Class { source, .. }
            | Element::Assertion { source, .. }
            | Element::Unknown { source, .. } => *source,
        }
    }
}
