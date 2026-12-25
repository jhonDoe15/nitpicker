//! refa 0.12.1 (MIT) automata for the rules that compare languages: its JS parser into the RE AST, NFAs and DFAs built
//! node for node as refa builds them, so that the node limits the plugin sets give up exactly where refa gives up.
pub mod dfa;
pub mod languages;
pub mod nfa;
pub mod parser;
#[cfg(test)]
mod tests;
pub mod transform;
pub mod tree;

use crate::typescript::rules::regexp::ast::Id;
use nfa::{Factory, Graph, Unsupported};
use parser::{Assertions, Backreferences, Options, Parser};

/// Why an automaton was not made: refa throws (`Thrown`, which the plugin catches), or the engine cannot follow
/// what refa would do (`Refused`, which leaves the file to ESLint).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fail {
    Thrown,
    Refused,
}

const LIMIT: usize = 1000;

/// `toNfa` of `canAbsorbElementFormal`: the element parsed and built with node limits of 1000.
fn element_nfa(graph: &mut Graph, parser: &mut Parser, id: Id) -> Result<nfa::Nfa, Fail> {
    let options = Options {
        max_nodes: LIMIT,
        ..Options::new(Backreferences::Throw, Assertions::Throw)
    };
    let expression = parser.parse(id, options)?;
    let mut factory = Factory::new(LIMIT);
    let unsupported = (Unsupported::Throw, Unsupported::Throw);
    nfa::from_regex(graph, &expression.alternatives, parser.max, unsupported, &mut factory)
}

/// `canAbsorbElementFormal` once the plugin has found no assertions: whether `Q` and `QE?` accept the same words,
/// `None` where refa throws (a node limit, a backreference it cannot resolve).
pub fn can_absorb(parser: &mut Parser, quantifier: Id, element: Id) -> Result<Option<bool>, Fail> {
    let mut graph = Graph::default();
    let attempt = (|| {
        let mut quantified = element_nfa(&mut graph, parser, quantifier)?;
        let alone = dfa::from_nfa(&graph, &quantified, LIMIT)?;
        let mut after = element_nfa(&mut graph, parser, element)?;
        let mut factory = Factory::new(10_000);
        nfa::normalize(&mut graph, &mut factory, &mut after)?;
        nfa::quantify(&mut graph, &mut factory, &mut after, 0.0, 1.0)?;
        nfa::append(&mut graph, &mut quantified, &after)?;
        let with = dfa::from_nfa(&graph, &quantified, LIMIT)?;
        Ok(dfa::structurally_equal(&dfa::minimize(&alone), &dfa::minimize(&with)))
    })();
    match attempt {
        Ok(same) => Ok(Some(same)),
        Err(Fail::Thrown) => Ok(None),
        Err(Fail::Refused) => Err(Fail::Refused),
    }
}
