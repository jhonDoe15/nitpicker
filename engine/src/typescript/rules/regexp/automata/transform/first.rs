//! refa's `getFirstCharConsumedBy` and `getFirstCharAfter` over the RE AST: the first character an element consumes
//! in a direction, and the first character after an element, found by following the paths after it up to the root.
use super::analysis::{alternatives_length_range, has_inner_assertion};
use crate::typescript::rules::regexp::analysis::chars::CharSet;
use crate::typescript::rules::regexp::automata::tree::{Concat, Element};

/// `FirstLookChar`.
#[derive(Clone, Debug)]
pub struct Look {
    pub char: CharSet,
    pub edge: bool,
    pub exact: bool,
}

/// `FirstConsumedChar`: `look` is only read when `empty`.
#[derive(Clone, Debug)]
pub struct Consumed {
    pub char: CharSet,
    pub exact: bool,
    pub empty: bool,
    pub look: Look,
}

fn accepting(max: u32) -> Look {
    Look {
        char: CharSet::all(max),
        edge: true,
        exact: true,
    }
}

fn empty_word(max: u32, look: Option<Look>) -> Consumed {
    Consumed {
        char: CharSet::empty(max),
        exact: true,
        empty: true,
        look: look.unwrap_or_else(|| accepting(max)),
    }
}

fn full(char: CharSet, exact: bool) -> Consumed {
    let max = char.max;
    Consumed {
        char,
        exact,
        empty: false,
        look: accepting(max),
    }
}

/// `CharUnion`.
struct Union {
    char: CharSet,
    exact: bool,
}

impl Union {
    fn new(max: u32) -> Union {
        Union {
            char: CharSet::empty(max),
            exact: true,
        }
    }

    fn add(&mut self, char: &CharSet, exact: bool) {
        if self.exact && !exact && !self.char.is_superset_of(char) {
            self.exact = false;
        } else if !self.exact && exact && char.is_superset_of(&self.char) {
            self.exact = true;
        }
        self.char = self.char.union(char);
    }
}

/// `firstConsumedCharUnion`.
pub fn union(items: &[Consumed], max: u32) -> Consumed {
    let mut chars = Union::new(max);
    let mut looks: Vec<&Look> = Vec::new();
    for item in items {
        chars.add(&item.char, item.exact);
        if item.empty {
            looks.push(&item.look);
        }
    }
    if looks.is_empty() {
        return full(chars.char, chars.exact);
    }
    let mut look = Union::new(max);
    let mut edge = false;
    for item in looks {
        look.add(&item.char, item.exact);
        edge = edge || item.edge;
    }
    Consumed {
        char: chars.char,
        exact: chars.exact,
        empty: true,
        look: Look {
            char: look.char,
            exact: look.exact,
            edge,
        },
    }
}

/// `firstConsumedCharConcat`.
pub fn concat(items: impl IntoIterator<Item = Consumed>, max: u32) -> Consumed {
    let mut chars = Union::new(max);
    let mut look = accepting(max);
    for item in items {
        chars.add(&item.char.intersect(&look.char), look.exact && item.exact);
        if !item.empty {
            return full(chars.char, chars.exact);
        }
        let char = look.char.intersect(&item.look.char);
        let exact = (look.exact && item.look.exact) || char.is_empty();
        look = Look {
            char,
            exact,
            edge: look.edge && item.look.edge,
        };
    }
    Consumed {
        char: chars.char,
        exact: chars.exact,
        empty: true,
        look,
    }
}

/// `firstConsumedToLook`.
pub fn to_look(first: &Consumed) -> Look {
    if !first.empty {
        return Look {
            char: first.char.clone(),
            exact: first.exact,
            edge: false,
        };
    }
    let mut chars = Union::new(first.char.max);
    chars.add(&first.char, first.exact);
    chars.add(&first.look.char, first.look.exact);
    Look {
        char: chars.char,
        exact: chars.exact,
        edge: first.look.edge,
    }
}

/// `getFirstCharConsumedBy` of alternatives.
pub fn of_alternatives(alternatives: &[Concat], backward: bool, max: u32) -> Consumed {
    let items: Vec<Consumed> = alternatives
        .iter()
        .map(|concat| of_concat(concat, backward, max))
        .collect();
    union(&items, max)
}

pub fn of_concat(concat: &Concat, backward: bool, max: u32) -> Consumed {
    let elements = &concat.elements;
    if backward {
        return self::concat(
            elements.iter().rev().map(|element| of_element(element, backward, max)),
            max,
        );
    }
    self::concat(elements.iter().map(|element| of_element(element, backward, max)), max)
}

fn misdirected(max: u32) -> Consumed {
    empty_word(
        max,
        Some(Look {
            char: CharSet::all(max),
            edge: true,
            exact: false,
        }),
    )
}

pub fn of_element(element: &Element, backward: bool, max: u32) -> Consumed {
    match element {
        Element::Alternation { alternatives, .. } => of_alternatives(alternatives, backward, max),
        Element::Assertion {
            alternatives,
            behind,
            negate,
            ..
        } => {
            if *behind != backward {
                return misdirected(max);
            }
            if !*negate {
                return empty_word(max, Some(to_look(&of_alternatives(alternatives, backward, max))));
            }
            if has_inner_assertion(alternatives) {
                return misdirected(max);
            }
            let first = of_alternatives(alternatives, backward, max);
            let range = alternatives_length_range(alternatives);
            match range {
                _ if first.empty => full(CharSet::empty(max), true),
                None => full(CharSet::empty(max), true),
                Some((_, high)) if !first.exact || high != 1.0 => misdirected(max),
                Some(_) => empty_word(
                    max,
                    Some(Look {
                        char: first.char.negate(),
                        edge: true,
                        exact: true,
                    }),
                ),
            }
        }
        Element::Class { chars, .. } => full(chars.clone(), true),
        Element::Quantifier {
            alternatives,
            min,
            max: most,
            ..
        } => {
            if *most == 0.0 {
                return empty_word(max, None);
            }
            let first = of_alternatives(alternatives, backward, max);
            if *min == 0.0 {
                union(&[empty_word(max, None), first], max)
            } else {
                first
            }
        }
        Element::Unknown { .. } => full(CharSet::all(max), false),
    }
}

/// A path to an element: from the root's alternatives, the alternative and element index taken at each level.
pub type Path = [(usize, usize)];

fn concat_at<'t>(root: &'t [Concat], path: &Path) -> &'t Concat {
    let mut alternatives = root;
    let mut concat = &root[path[0].0];
    for (alternative, element) in path {
        concat = &alternatives[*alternative];
        if let Some(inner) = concat.elements[*element].alternatives() {
            alternatives = inner;
        }
    }
    concat
}

/// The element a path leads to.
pub fn element_at<'t>(root: &'t [Concat], path: &Path) -> &'t Element {
    let (_, index) = path[path.len() - 1];
    &concat_at(root, path).elements[index]
}

enum Next {
    Stop,
    End,
    At(Vec<(usize, usize)>),
}

/// `getNextElement` of `followPaths`: what comes after the element of `path`, with the loops (quantifiers with a
/// maximum above 1) left on the way, nearest first.
fn next_element<'t>(
    root: &'t [Concat],
    path: &Path,
    empty: bool,
    backward: bool,
    loops: &mut Vec<&'t Element>,
) -> Next {
    if !empty {
        return Next::Stop;
    }
    let (alternative, index) = path[path.len() - 1];
    let parent = concat_at(root, path);
    let next = if backward {
        index.checked_sub(1)
    } else {
        Some(index + 1)
    };
    if let Some(next) = next.filter(|next| *next < parent.elements.len()) {
        let mut moved = path.to_vec();
        moved.pop();
        moved.push((alternative, next));
        return Next::At(moved);
    }
    let outer = &path[..path.len() - 1];
    if outer.is_empty() {
        return Next::End;
    }
    match element_at(root, outer) {
        Element::Assertion { .. } => Next::End,
        Element::Quantifier { max, .. } if *max > 1.0 => {
            loops.push(element_at(root, outer));
            next_element(root, outer, empty, backward, loops)
        }
        _ => next_element(root, outer, empty, backward, loops),
    }
}

/// `getFirstCharAfter` of the element at `path` under the root alternatives.
pub fn after(root: &[Concat], path: &Path, backward: bool, max: u32) -> Look {
    let mut state = empty_word(max, None);
    let mut path = path.to_vec();
    loop {
        let mut loops = Vec::new();
        let next = next_element(root, &path, state.empty, backward, &mut loops);
        for quantifier in loops {
            let entered = concat_with(&state, quantifier, backward, max);
            state = union(&[state, entered], max);
        }
        match next {
            Next::Stop | Next::End => return to_look(&state),
            Next::At(moved) => {
                state = concat_with(&state, element_at(root, &moved), backward, max);
                path = moved;
            }
        }
    }
}

fn concat_with(state: &Consumed, element: &Element, backward: bool, max: u32) -> Consumed {
    concat([state.clone(), of_element(element, backward, max)], max)
}
