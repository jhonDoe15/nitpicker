//! The rules that ask what comes before and after an element: no-contradiction-with-assertion,
//! no-useless-assertions, no-useless-lazy, prefer-predefined-assertion. They share the pattern's cache of first
//! characters, which the plugin fills in the order its visitor calls the rules, so they run in that order: each node
//! as the visitor enters it, the rules by name, then what runs when the pattern is left.
mod assertions;
mod contradiction;
mod lazy;
mod predefined;

use crate::typescript::rules::regexp::ast::Kind;
use crate::typescript::rules::regexp::run::Run;

pub fn check(run: &mut Run) {
    let mut useless = assertions::Useless::default();
    for id in 0..run.pattern.nodes.len() {
        match run.pattern.node(id).kind {
            Kind::Assertion(look) => {
                contradiction::check(run, id, look);
                useless.enter(run, id);
                predefined::check(run, id, look);
            }
            Kind::Quantifier => lazy::check(run, id),
            _ => {}
        }
    }
    useless.leave(run);
}
