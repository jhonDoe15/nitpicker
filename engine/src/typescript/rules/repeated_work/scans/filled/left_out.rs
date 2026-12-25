//! `filled/left-out.mts`: whether every pass of a loop adds an entry, or writes down what it left out in a list that
//! ends the code before the pairing when anything is in it.
use super::super::guards::facts::{Fact, ends_here, facts_at};
use super::super::guards::flags::raised_flag;
use super::super::guards::lengths::{is_known_empty, list_of};
use super::super::guards::statements_of;
use super::super::guards::unchanged::only_reads;
use super::Filling;
use crate::typescript::rules::repeated_runs::is_function;
use crate::typescript::rules::repeated_work::plain;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::costly_forms::runs::method_call_on;
use oxc_semantic::SymbolId;

const LOOPS: &[&str] = &[
    "DoWhileStatement",
    "ForInStatement",
    "ForOfStatement",
    "ForStatement",
    "WhileStatement",
];

struct Search<'c, 'a, 's> {
    scopes: &'c Scopes<'a, 's>,
    text: &'c str,
    filling: Filling<'s>,
    at: Node<'s>,
}

fn statements_in(branch: Node) -> Vec<Node> {
    if branch.is("BlockStatement") {
        branch.nodes("body")
    } else {
        vec![branch]
    }
}

fn loop_left_by(skip: Node) -> Option<Node> {
    let Some(label) = skip.node("label") else {
        return skip.ancestors().find(|outer| LOOPS.contains(&outer.kind()));
    };
    let named = |outer: &Node| {
        let holder = outer.parent().filter(|holder| holder.is("LabeledStatement"));
        holder
            .and_then(|holder| holder.node("label"))
            .is_some_and(|other| other.name() == label.name())
    };
    skip.ancestors().find(named)
}

impl<'s> Search<'_, '_, 's> {
    fn is_only_filled_before(&self, errors: SymbolId, check: Node) -> bool {
        let names: Vec<Node> = self
            .scopes
            .defs(errors)
            .iter()
            .map(|definition| definition.name)
            .collect();
        let earlier = self
            .scopes
            .references(errors)
            .into_iter()
            .map(|reference| reference.identifier);
        earlier
            .filter(|used| !names.contains(used) && used.start() < check.start())
            .all(|used| {
                only_reads(used) || method_call_on(used).is_some_and(|method| method.name.as_deref() == Some("push"))
            })
    }

    fn holds_after(&self, is_clear: impl Fn(&Fact) -> bool) -> bool {
        let after = self.filling.walk.node.end();
        facts_at(self.text, self.at)
            .iter()
            .any(|fact| fact.since.start() >= after && is_clear(fact))
    }

    fn pushed_to(&self, value: Node<'s>) -> Option<SymbolId> {
        let callee = value
            .node("callee")
            .filter(|callee| value.is("CallExpression") && callee.is("MemberExpression"))?;
        let list = callee.node("object")?;
        let pushes = method_call_on(list).is_some_and(|method| method.name.as_deref() == Some("push"));
        if pushes { list_of(self.scopes, list) } else { None }
    }

    fn is_recorded_by(&self, statement: Node<'s>) -> bool {
        let Some(value) = statement
            .node("expression")
            .filter(|_| statement.is("ExpressionStatement"))
            .map(plain)
        else {
            return false;
        };
        if let Some(errors) = self.pushed_to(value) {
            return self.holds_after(|fact| {
                is_known_empty(self.scopes, self.text, fact, errors) && self.is_only_filled_before(errors, fact.since)
            });
        }
        raised_flag(self.scopes, value).is_some_and(|flag| self.holds_after(|fact| flag.is_clear(self.scopes, fact)))
    }

    fn is_recorded(&self, statements: &[Node<'s>]) -> bool {
        statements.iter().any(|statement| self.is_recorded_by(*statement))
    }

    /// Whether a node ends this pass and starts the next one.
    fn skips_pass(&self, node: Node<'s>) -> bool {
        let pass = self.filling.walk.pass;
        match node.kind() {
            "ReturnStatement" => is_function(pass) && node.ancestors().find(|outer| is_function(*outer)) == Some(pass),
            "ContinueStatement" => loop_left_by(node) == Some(pass),
            _ => false,
        }
    }

    fn is_skip_recorded(&self, skip: Node<'s>) -> bool {
        let siblings = skip.parent().map(statements_of).unwrap_or_default();
        let before: Vec<Node> = siblings
            .into_iter()
            .filter(|sibling| sibling.end() <= skip.start())
            .collect();
        self.is_recorded(&before)
    }

    fn is_branch_kept(&self, choice: Node<'s>) -> bool {
        let holds = choice
            .node("consequent")
            .is_some_and(|then| self.filling.push.start() < then.end());
        let Some(other) = choice.node(if holds { "alternate" } else { "consequent" }) else {
            return false;
        };
        let statements = statements_in(other);
        let left = statements.last().is_some_and(|last| !self.skips_pass(*last));
        (left && ends_here(self.text, other)) || self.is_recorded(&statements)
    }
}

/// `keepsEveryElement`.
pub fn keeps_every_element<'s>(scopes: &Scopes<'_, 's>, text: &str, filling: Filling<'s>, at: Node<'s>) -> bool {
    let search = Search {
        scopes,
        text,
        filling,
        at,
    };
    let Filling { push, walk } = filling;
    let mut choices = push
        .ancestors()
        .filter(|outer| outer.is("IfStatement") && outer.start() >= walk.body.start());
    choices.all(|choice| search.is_branch_kept(choice))
        && walk
            .body
            .subtree()
            .filter(|node| node.start() < push.start() && search.skips_pass(*node))
            .all(|skip| search.is_skip_recorded(skip))
}
