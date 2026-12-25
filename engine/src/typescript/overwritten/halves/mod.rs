//! `overwritten-optional-spread`: two optional spreads that each set one half of the same condition, so that only the
//! last one is left.
mod handled;
mod message;
mod spreads;
mod terms;

use crate::typescript::ParsedFile;
use crate::typescript::overwritten::inputs::{Inputs, Part};
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::ObjectExpression;
use oxc_semantic::NodeId;
use spreads::{Entry, Setter};
use std::collections::BTreeMap;
use terms::{Term, denies, excludes};

const COMMAND: &str = "overwritten-optional-spread";
const EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

struct Object<'a, 'b> {
    inputs: Inputs<'a, 'b>,
    id: NodeId,
    object: &'b ObjectExpression<'b>,
    entries: Vec<Entry<'b>>,
}

impl<'b> Object<'_, 'b> {
    /// The inputs that each of two setters of a key asks for, where both can be given at once and nothing handles it.
    fn lost<'t>(&self, first: &'t Setter<'b>, second: &'t Setter<'b>) -> Option<(&'t Term, &'t Term)> {
        if !spreads::two_parts(first, second) || denies(&first.terms, &second.terms) {
            return None;
        }
        if excludes(&first.terms, &second.terms) {
            return None;
        }
        let own = |setter: &'t Setter<'b>, other: &'t Setter<'b>| {
            let asked = setter
                .terms
                .iter()
                .filter(|term| !other.terms.iter().any(|same| same.same(term)));
            let mut asked = asked.filter_map(|term| Some((term, term.asked()?.1)));
            asked.find(|(_, path)| self.inputs.uses(setter.value, path))
        };
        let ((a, from), (b, to)) = (own(first, second)?, own(second, first)?);
        let apart = !self.inputs.made_from(from, to) && !self.inputs.made_from(to, from);
        let mentions = |terms: &[Term], path: &[Part]| terms.iter().any(|term| term.mentions(path));
        let free = apart && !mentions(&first.terms, to) && !mentions(&second.terms, from);
        free.then_some((a, b))
    }

    fn row(&self, key: &str) -> Option<(u32, String)> {
        let setters: Vec<&Setter<'b>> = self
            .entries
            .iter()
            .filter_map(|entry| entry.setters.iter().find(|setter| setter.key == key))
            .collect();
        for (index, first) in setters.iter().enumerate() {
            if self
                .entries
                .iter()
                .any(|entry| entry.at > first.spread && entry.plain == Some(key))
            {
                continue;
            }
            for second in setters.iter().skip(index + 1) {
                let Some((a, b)) = self.lost(first, second) else {
                    continue;
                };
                let (Some((_, from)), Some((_, to))) = (a.asked(), b.asked()) else {
                    continue;
                };
                let both_later = setters
                    .iter()
                    .any(|later| later.spread > second.spread && later.asks(from) && later.asks(to));
                if both_later || handled::handled(&self.inputs, self.id, self.object, key, [from, to]) {
                    continue;
                }
                return Some((first.at, message::of(&self.inputs, first, second, [a, b])));
            }
        }
        None
    }
}

type Rows = BTreeMap<u32, String>;

fn rows(parsed: &ParsedFile) -> Rows {
    let nodes = Nodes::of(parsed.program);
    let mut rows = Rows::new();
    for node in nodes.semantic.nodes().iter() {
        let AstKind::ObjectExpression(object) = node.kind() else {
            continue;
        };
        let inputs = Inputs { nodes: &nodes };
        let entries = spreads::entries(&inputs, object);
        let mut keys: Vec<&str> = entries
            .iter()
            .flat_map(|entry| entry.setters.iter().map(|each| each.key))
            .collect();
        keys.sort_unstable();
        keys.dedup();
        let found = Object {
            inputs,
            id: node.id(),
            object,
            entries,
        };
        rows.extend(keys.iter().filter_map(|key| found.row(key)));
    }
    rows
}

pub fn run(args: &[String]) {
    let considered = |relative: &str| has_extension(relative, &EXTENSIONS);
    let concerned = |text: &str| text.contains("...");
    each_file(
        COMMAND,
        args,
        Check {
            considered,
            concerned,
            found: |parsed| Some(rows(parsed)),
        },
    );
}
