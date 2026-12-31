//! `simpler-boolean-logic`: boolean logic with a strictly simpler exact form (a double negation, a negated
//! equality, a ternary of boolean literals, an `if` returning `true` or `false`, nested `if`s, negated branches,
//! negations to factor out), reported with that form and fixed when the fix keeps every effect.
mod exact_fix;
mod factoring;
mod simplify;
mod statements;

use self::exact_fix::exact_fix_text;
use self::simplify::{Found, may_be_simpler, simpler_forms};
use crate::typescript::rules::Context;
use crate::typescript::rules::logic_terms::Term;
use crate::typescript::rules::logic_terms::estree::{is_term_part, to_typed_term};
use crate::typescript::rules::operands::nested_too_deep;
use crate::typescript::rules::support::fixes::{Edit, Fixes};
use crate::typescript::rules::support::nodes::fills_any;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::type_flags;
use std::cell::RefCell;
use std::collections::HashSet;

const RULE: &str = "simpler-boolean-logic";
const HOLDS_BLOCKS: [&str; 6] = [
    "BlockStatement",
    "IfStatement",
    "Program",
    "TSModuleBlock",
    "StaticBlock",
    "SwitchCase",
];
const BODY_OWNERS: [&str; 7] = [
    "WhileStatement",
    "DoWhileStatement",
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
    "LabeledStatement",
    "WithStatement",
];
const LOOP_TESTS: [&str; 3] = ["WhileStatement", "DoWhileStatement", "ForStatement"];
const LISTS: [&str; 5] = [
    "Program",
    "StaticBlock",
    "SwitchCase",
    "TSModuleBlock",
    "BlockStatement",
];
const TYPE_PROBES: [&str; 3] = ["Identifier", "MemberExpression", "CallExpression"];
const TYPE_SYNTAX: [&str; 6] = [
    "TSAsExpression",
    "TSNonNullExpression",
    "TSSatisfiesExpression",
    "TSTypeAssertion",
    "TSInstantiationExpression",
    "TSTypeParameterInstantiation",
];

struct Scan<'s> {
    source: &'s str,
    types: Option<&'s RefCell<Types>>,
    type_syntax: Vec<(u32, u32)>,
    comments: Vec<(u32, u32)>,
    found: Vec<(Found, Option<String>)>,
}

fn holds_any((start, end): (u32, u32), inner: &[(u32, u32)]) -> bool {
    inner.iter().any(|(from, to)| *from >= start && *to <= end)
}

/// `booleanTypes`: a name, member read or call whose type is `boolean` or a union of boolean types only.
fn is_boolean_typed(types: Option<&RefCell<Types>>, node: Node) -> bool {
    if !TYPE_PROBES.contains(&node.kind()) {
        return false;
    }
    let Some(mut types) = types.map(RefCell::borrow_mut) else {
        return false;
    };
    let Some(kind) = types.type_at(node.start(), node.end()) else {
        types.refuse("the compiler has no type for a part of a boolean condition");
        return false;
    };
    let parts = if kind.flags & type_flags::UNION != 0 {
        types.parts(&kind).to_vec()
    } else {
        vec![kind]
    };
    parts.iter().all(|part| part.flags & type_flags::BOOLEAN_LIKE != 0)
}

fn own_list(node: Node) -> Option<Vec<Node>> {
    match node.kind() {
        "Program" | "TSModuleBlock" | "StaticBlock" => Some(node.nodes("body")),
        "SwitchCase" => Some(node.nodes("consequent")),
        _ => None,
    }
}

fn is_statement_selector(node: Node) -> bool {
    LISTS.contains(&node.kind()) || node.kind().ends_with("Statement") || node.kind().ends_with("Declaration")
}

fn statement_list(node: Node) -> Vec<Node> {
    if let Some(own) = own_list(node) {
        return own;
    }
    let parent = node.parent();
    if node.is("BlockStatement") {
        return if parent.is_some_and(|parent| HOLDS_BLOCKS.contains(&parent.kind())) {
            Vec::new()
        } else {
            node.nodes("body")
        };
    }
    let is_body =
        parent.is_some_and(|parent| BODY_OWNERS.contains(&parent.kind()) && parent.node("body") == Some(node));
    if is_body { vec![node] } else { Vec::new() }
}

fn is_inner_part(node: Option<Node>) -> bool {
    node.is_some_and(|node| is_term_part(node) && !node.kind().ends_with("Statement"))
}

fn expression_root(node: Node) -> Option<Node> {
    let root = std::iter::once(node)
        .chain(node.ancestors())
        .find(|current| !is_inner_part(current.parent()))?;
    (!root.parent().is_some_and(is_term_part)).then_some(root)
}

fn is_loop_test(node: Node) -> bool {
    fills_any(node, &LOOP_TESTS, "test")
}

fn is_checked_expression(node: Node) -> bool {
    match node.kind() {
        "UnaryExpression" => node.text("operator").as_deref() == Some("!"),
        "LogicalExpression" | "ConditionalExpression" => true,
        _ => false,
    }
}

impl Scan<'_> {
    fn term(&self, node: Node) -> Term {
        to_typed_term(node, self.source, &|part| is_boolean_typed(self.types, part))
    }

    /// The term if every value in it were a boolean. A simpler form needs more parts to be booleans, never fewer, so
    /// no type is asked for where this term has none.
    fn assumed(&self, node: Node) -> Term {
        to_typed_term(node, self.source, &|part| TYPE_PROBES.contains(&part.kind()))
    }

    fn report(&mut self, root: &Term, boolean_context: bool) {
        for found in simpler_forms(root, boolean_context)
            .into_iter()
            .filter(|found| !holds_any(found.range, &self.type_syntax))
        {
            let text = if holds_any(found.range, &self.comments) {
                None
            } else {
                exact_fix_text(root, &found.term, self.source)
            };
            self.found.push((found, text));
        }
    }

    fn check_statements(&mut self, node: Node) {
        let statements = statement_list(node);
        let (Some(first), Some(last)) = (statements.first(), statements.last()) else {
            return;
        };
        let assumed = statements.iter().map(|statement| self.assumed(*statement)).collect();
        if !may_be_simpler(Term::new("block", None, assumed), false) {
            return;
        }
        let range = Some((first.start(), last.end()));
        let children = statements.iter().map(|statement| self.term(*statement)).collect();
        self.report(&Term::new("block", None, children).placed(range), false);
    }

    fn check_expression(&mut self, node: Node, seen: &mut HashSet<u32>) {
        let Some(root) = expression_root(node) else { return };
        let boolean_context = is_loop_test(root);
        if seen.insert(root.index) && may_be_simpler(self.assumed(root), boolean_context) {
            let term = self.term(root);
            self.report(&term, boolean_context);
        }
    }
}

fn message(found: &Found) -> String {
    let form = &found.form;
    if found.swapped {
        format!("Write this boolean logic in its simpler exact form: `{form}`, with the two branches swapped.")
    } else {
        format!("Write this boolean logic in its simpler exact form: `{form}`.")
    }
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let types = context.types;
    if view.nodes().any(nested_too_deep) {
        return;
    }
    let comments = context
        .file
        .program
        .comments
        .iter()
        .map(|comment| (comment.span.start, comment.span.end))
        .collect();
    let type_syntax = view
        .nodes()
        .filter(|node| TYPE_SYNTAX.contains(&node.kind()))
        .map(|node| (node.start(), node.end()))
        .collect();
    let mut scan = Scan {
        source: context.file.text,
        types,
        type_syntax,
        comments,
        found: Vec::new(),
    };
    let mut seen = HashSet::new();
    for node in view.nodes() {
        if is_statement_selector(node) {
            scan.check_statements(node);
        }
        if is_checked_expression(node) {
            scan.check_expression(node, &mut seen);
        }
        if types.is_some_and(|types| types.borrow().refused.is_some()) {
            return;
        }
    }
    for (found, text) in scan.found {
        let (start, end) = found.range;
        match text {
            Some(text) => context.report_fixing(
                RULE,
                (start, Some(end)),
                message(&found),
                &Fixes::fix(vec![Edit::replace(start, end, text)]),
            ),
            None => context.report_range(RULE, start, Some(end), message(&found)),
        }
    }
}
