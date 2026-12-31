//! `shorter-condition`: conditions with an exactly equivalent form that has fewer operands.
mod unboxing;

use super::facts::terms::term_of;
use super::flow::Scope;
use super::flow::names::integer_names;
use super::node::{Node, NodeMap, Tree, each};
use super::reading::types::declared_types;
use super::unit::{Language, Unit};
use crate::solver::asked::Asked;
use crate::typescript::rules::shorter_logic::guards::GuardOptions;
use crate::typescript::rules::shorter_logic::render::{C_STYLE, PYTHON_STYLE, Style, render_texts};
use crate::typescript::rules::shorter_logic::search::find_shorter;
use crate::typescript::rules::shorter_logic::skeleton::{Leaf, Source, leaves_of, skeleton_from};
use std::rc::Rc;
use unboxing::is_unboxing_guard;

/// The length at which the text of a node is cut short.
const SNIPPET_LIMIT: usize = 60;
const NO_TEXT: &str = "\0no-text";

pub struct Shorter {
    pub node: Tree,
    pub condition: String,
    pub form: String,
    pub reason: String,
}

struct Search<'u> {
    unit: &'u Unit,
    scope: Scope,
    style: Style,
    solver: Asked,
    /// The conditions of an `if`, a `while` or a conditional.
    tests: NodeMap<()>,
}

fn is_connective(node: &Node) -> bool {
    node.is_chain() || (node.is("unary") && node.value_is("!"))
}

fn is_cut(text: &str) -> bool {
    text.ends_with("...") && text.encode_utf16().count() >= SNIPPET_LIMIT
}

/// The whole source of a leaf, or a mark when the tree does not hold it.
fn source_text(node: Option<&Tree>) -> String {
    let text = node.and_then(|node| node.text.as_ref().or(node.value.as_ref().filter(|_| node.is("name"))));
    text.filter(|text| !is_cut(text))
        .map_or_else(|| NO_TEXT.to_string(), |text| text.to_string())
}

fn scope_of(unit: &Unit) -> Scope {
    Scope {
        integers: integer_names(&unit.tree),
        loose_booleans: unit.language == Language::Python,
        unbounded: false,
        kotlin: unit.language == Language::Kotlin,
        references: unit.language.is_jvm(),
        shadowed: Default::default(),
        types: declared_types(&unit.tree),
        enums: Default::default(),
    }
}

impl Search<'_> {
    fn shorter(&mut self, root: &Tree) -> Option<Shorter> {
        let term = term_of(root, &self.scope.terms())?;
        let source = Source {
            child: &|node: &Option<&Tree>, at| node.and_then(|node| node.children.get(at)),
            text: &|_, node| source_text(*node),
        };
        let skeleton = skeleton_from(&term, &Some(root), &source);
        if leaves_of(&skeleton).iter().any(|leaf| leaf.text == NO_TEXT) {
            return None;
        }
        let is_java = self.unit.language == Language::Java;
        let options = GuardOptions {
            boolean_context: self.unit.language != Language::Python || self.tests.has(root),
            is_pinned: &|leaf: &Leaf, leaves: &[Rc<Leaf>]| is_java && is_unboxing_guard(leaf, leaves),
            is_boolean: &|_| false,
        };
        let found = find_shorter(&skeleton, &options, (&mut self.solver, self.style))?;
        let written = root.text.as_ref().filter(|text| !is_cut(text));
        Some(Shorter {
            node: root.clone(),
            condition: written.map_or_else(|| render_texts(&skeleton, self.style), |text| text.to_string()),
            form: found.form,
            reason: found.reasons.join("; "),
        })
    }
}

pub fn shorter_conditions(unit: &Unit) -> Vec<Shorter> {
    let mut roots = Vec::new();
    let mut inner = NodeMap::default();
    let mut tests = NodeMap::default();
    each(&unit.tree, &mut |node| {
        if matches!(node.kind, "if" | "while" | "conditional") {
            node.children.iter().take(1).for_each(|test| {
                tests.insert(test, ());
            });
        }
        if is_connective(node) {
            roots.push(node.clone());
            node.children.iter().for_each(|child| {
                inner.insert(child, ());
            });
        }
    });
    roots.retain(|root| !inner.has(root));
    if roots.is_empty() {
        return Vec::new();
    }
    let mut search = Search {
        unit,
        scope: scope_of(unit),
        style: match unit.language {
            Language::Python => PYTHON_STYLE,
            _ => C_STYLE,
        },
        solver: Asked::default(),
        tests,
    };
    roots.iter().filter_map(|root| search.shorter(root)).collect()
}
