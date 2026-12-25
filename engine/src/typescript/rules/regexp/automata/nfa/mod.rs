//! refa's `NFA`: nodes with ordered maps of incoming and outgoing transitions, built from the RE AST the way refa
//! builds them (`NFA.fromRegex`), node for node, so that its node limits and the DFAs made from it come out the same.
pub mod intersect;
mod ops;
mod quantify;

use super::Fail;
use super::tree::{Concat, Element};
use crate::typescript::rules::regexp::analysis::chars::CharSet;
pub use ops::{append, copy, normalize, union_copy};
pub use quantify::quantify;

pub type State = usize;

/// A JavaScript `Map` from node to characters: insertion order kept, deletion keeps the order of the rest.
#[derive(Clone, Default, Debug)]
pub struct Edges(pub Vec<(State, CharSet)>);

impl Edges {
    pub fn get(&self, state: State) -> Option<&CharSet> {
        self.0.iter().find(|(at, _)| *at == state).map(|(_, set)| set)
    }

    pub fn has(&self, state: State) -> bool {
        self.get(state).is_some()
    }

    /// `set(state, current ∪ set)`.
    fn add(&mut self, state: State, set: &CharSet) {
        match self.0.iter_mut().find(|(at, _)| *at == state) {
            Some((_, current)) => *current = current.union(set),
            None => self.0.push((state, set.clone())),
        }
    }

    pub fn delete(&mut self, state: State) {
        if let Some(index) = self.0.iter().position(|(at, _)| *at == state) {
            self.0.remove(index);
        }
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn keys(&self) -> Vec<State> {
        self.0.iter().map(|(at, _)| *at).collect()
    }
}

#[derive(Default, Debug)]
pub struct Node {
    pub out: Edges,
    pub inc: Edges,
}

/// Every node made so far, the nodes of several NFAs at once.
#[derive(Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
}

impl Graph {
    pub fn link(&mut self, from: State, to: State, via: &CharSet) {
        self.nodes[from].out.add(to, via);
        self.nodes[to].inc.add(from, via);
    }

    pub fn unlink(&mut self, from: State, to: State) {
        self.nodes[from].out.delete(to);
        self.nodes[to].inc.delete(from);
    }

    pub fn unlink_all_out(&mut self, state: State) {
        for to in self.nodes[state].out.keys() {
            self.nodes[to].inc.delete(state);
        }
        self.nodes[state].out.0.clear();
    }

    pub fn unlink_all_in(&mut self, state: State) {
        for from in self.nodes[state].inc.keys() {
            self.nodes[from].out.delete(state);
        }
        self.nodes[state].inc.0.clear();
    }

    pub fn out(&self, state: State) -> &Edges {
        &self.nodes[state].out
    }
}

/// A `LimitedNodeFactory`: refuses the node past its limit.
pub struct Factory {
    count: usize,
    limit: usize,
}

impl Factory {
    pub fn new(limit: usize) -> Factory {
        Factory { count: 0, limit }
    }

    pub fn create(&mut self, graph: &mut Graph) -> Result<State, Fail> {
        self.count += 1;
        if self.count > self.limit {
            return Err(Fail::Thrown);
        }
        graph.nodes.push(Node::default());
        Ok(graph.nodes.len() - 1)
    }
}

/// An NFA (or sub graph): its initial node and its final nodes, a JavaScript `Set` in insertion order.
#[derive(Clone, Debug)]
pub struct Nfa {
    pub initial: State,
    pub finals: Vec<State>,
    pub max: u32,
}

impl Nfa {
    pub fn is_final(&self, state: State) -> bool {
        self.finals.contains(&state)
    }

    pub fn add_final(&mut self, state: State) {
        if !self.is_final(state) {
            self.finals.push(state);
        }
    }

    pub fn delete_final(&mut self, state: State) {
        self.finals.retain(|at| *at != state);
    }
}

/// `NFA.empty`: one node, no final.
pub fn empty(graph: &mut Graph, max: u32) -> Nfa {
    graph.nodes.push(Node::default());
    Nfa {
        initial: graph.nodes.len() - 1,
        finals: Vec::new(),
        max,
    }
}

/// `NFA.all`: one final node that loops on every character.
pub fn all(graph: &mut Graph, max: u32) -> Nfa {
    graph.nodes.push(Node::default());
    let initial = graph.nodes.len() - 1;
    graph.link(initial, initial, &CharSet::all(max));
    Nfa {
        initial,
        finals: vec![initial],
        max,
    }
}

/// How `NFA.fromRegex` treats assertions and unknowns: refuse them (`throw`) or drop their paths (`disable`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Unsupported {
    Throw,
    Disable,
}

struct Builder<'g> {
    graph: &'g mut Graph,
    factory: &'g mut Factory,
    max: u32,
    assertions: Unsupported,
    unknowns: Unsupported,
}

/// `NFA.fromRegex` of the alternatives.
pub fn from_regex(
    graph: &mut Graph,
    alternatives: &[Concat],
    max: u32,
    (assertions, unknowns): (Unsupported, Unsupported),
    factory: &mut Factory,
) -> Result<Nfa, Fail> {
    let mut builder = Builder {
        graph,
        factory,
        max,
        assertions,
        unknowns,
    };
    builder.alternation(alternatives)
}

impl Builder<'_> {
    fn empty(&mut self, final_initial: bool) -> Result<Nfa, Fail> {
        let initial = self.factory.create(self.graph)?;
        let finals = if final_initial { vec![initial] } else { Vec::new() };
        Ok(Nfa {
            initial,
            finals,
            max: self.max,
        })
    }

    fn alternation(&mut self, alternatives: &[Concat]) -> Result<Nfa, Fail> {
        let Some((first, rest)) = alternatives.split_first() else {
            return self.empty(false);
        };
        let mut base = self.concatenation(first)?;
        for alternative in rest {
            let other = self.concatenation(alternative)?;
            ops::union(self.graph, &mut base, &other);
        }
        Ok(base)
    }

    fn concatenation(&mut self, concat: &Concat) -> Result<Nfa, Fail> {
        let Some((first, rest)) = concat.elements.split_first() else {
            return self.empty(true);
        };
        let Some(mut base) = self.create(first)? else {
            return self.empty(false);
        };
        for element in rest {
            if base.finals.is_empty() {
                break;
            }
            self.append_element(element, &mut base)?;
        }
        Ok(base)
    }

    fn quantifier(&mut self, alternatives: &[Concat], min: f64, max: f64) -> Result<Nfa, Fail> {
        let mut base = self.alternation(alternatives)?;
        quantify(self.graph, self.factory, &mut base, min, max)?;
        Ok(base)
    }

    fn check(&self, chars: &CharSet) -> Result<(), Fail> {
        if chars.max == self.max {
            Ok(())
        } else {
            Err(Fail::Thrown)
        }
    }

    fn append_element(&mut self, element: &Element, base: &mut Nfa) -> Result<(), Fail> {
        match element {
            Element::Class { chars, .. } => {
                self.check(chars)?;
                if chars.is_empty() {
                    ops::make_empty(self.graph, base);
                } else {
                    let state = self.factory.create(self.graph)?;
                    for from in base.finals.clone() {
                        self.graph.link(from, state, chars);
                    }
                    base.finals = vec![state];
                }
            }
            Element::Quantifier {
                alternatives, min, max, ..
            } => {
                if *max > 0.0 {
                    let after = self.quantifier(alternatives, *min, *max)?;
                    ops::append_graph(self.graph, base, &after);
                }
            }
            other => match self.create(other)? {
                None => ops::make_empty(self.graph, base),
                Some(after) => ops::append_graph(self.graph, base, &after),
            },
        }
        Ok(())
    }

    fn create(&mut self, element: &Element) -> Result<Option<Nfa>, Fail> {
        match element {
            Element::Alternation { alternatives, .. } => self.alternation(alternatives).map(Some),
            Element::Assertion { .. } => match self.assertions {
                Unsupported::Disable => Ok(None),
                Unsupported::Throw => Err(Fail::Thrown),
            },
            Element::Class { chars, .. } => {
                self.check(chars)?;
                if chars.is_empty() {
                    return Ok(None);
                }
                let initial = self.factory.create(self.graph)?;
                let last = self.factory.create(self.graph)?;
                self.graph.link(initial, last, chars);
                Ok(Some(Nfa {
                    initial,
                    finals: vec![last],
                    max: self.max,
                }))
            }
            Element::Quantifier {
                alternatives, min, max, ..
            } => self.quantifier(alternatives, *min, *max).map(Some),
            Element::Unknown { .. } => match self.unknowns {
                Unsupported::Disable => Ok(None),
                Unsupported::Throw => Err(Fail::Thrown),
            },
        }
    }
}
