//! What a run knows: conditions as terms of the shared solver, and which way a later condition goes for it.
use super::run::state::{Fact, State, is_part_of};
use super::{File, RESPONSES};
use crate::solver::Verdict;
use crate::solver::facts::solve_facts;
use crate::typescript::rules::handlers::walk::named_member;
use crate::typescript::rules::logic_terms::{Term, any_node, key, logical, not};
use crate::typescript::rules::support::nodes::{TYPE_WRAPPERS, is_identifier};
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;
use std::rc::Rc;

const OPEN_CHECKS: [&str; 5] = ["headersSent", "writableEnded", "writableFinished", "finished", "sent"];
const MOST_USED: usize = 12;
/// A longer condition is not compared with what the run knows.
const LONGEST: u32 = 300;
pub const COUNTS: [&str; 2] = [".length", ".size"];

/// The text of an expression without spaces, optional chaining and non-null marks.
pub fn plain_text(text: &str, node: Node) -> String {
    let source = text.get(node.start() as usize..node.end() as usize).unwrap_or_default();
    let joined: String = source.split_whitespace().collect();
    joined
        .replace("?.[", "[")
        .replace("?.(", "(")
        .replace("?.", ".")
        .replace("!.", ".")
}

/// The expression without type wrappers, optional chains and `await`.
pub fn bare(mut node: Node) -> Node {
    loop {
        let field = if node.is("AwaitExpression") {
            "argument"
        } else {
            "expression"
        };
        let wraps = node.is("AwaitExpression") || TYPE_WRAPPERS.contains(&node.kind());
        match node.node(field).filter(|_| wraps) {
            Some(inner) => node = inner,
            None => return node,
        }
    }
}

pub fn is_nullish(node: Node) -> bool {
    (node.is("Literal") && node.is_null_value()) || is_identifier(Some(node), "undefined")
}

/// `res.headersSent`, `reply.sent`: whether the answer is still open.
pub fn is_open_check(file: &File, node: Node) -> bool {
    let named = node.is("MemberExpression")
        && node
            .node("property")
            .and_then(|property| property.name())
            .is_some_and(|name| OPEN_CHECKS.contains(&name.as_ref()));
    let is_held = |object: Node| named_member(object).is_some_and(|name| RESPONSES.contains(&name.as_str()));
    named
        && node
            .node("object")
            .map(bare)
            .is_some_and(|object| file.is_response(object) || is_held(object))
}

fn literal(value: &str) -> Term {
    Term::new("literal", Some(value), Vec::new())
}

pub fn atom(text: &str) -> Term {
    Term::new("name", Some(text), Vec::new())
}

fn is_enum_member(node: Node) -> bool {
    let root = node
        .node("object")
        .filter(|_| node.is("MemberExpression") && !node.flag("computed"));
    root.filter(|root| root.is("Identifier"))
        .and_then(|root| root.name())
        .is_some_and(|name| name.starts_with(|first: char| first.is_ascii_uppercase()))
}

/// The literal term of a value that cannot change: text, a number or a member of an enum.
fn constant(text: &str, node: Node) -> Option<Term> {
    if node.is("Literal") && !is_nullish(node) {
        let number = text
            .get(node.start() as usize..)
            .is_some_and(|rest| rest.starts_with(|first: char| first.is_ascii_digit()));
        let shown = plain_text(text, node);
        return Some(if number {
            literal(&shown)
        } else {
            literal(&format!("\"{}\"", node.text("value").unwrap_or(shown.into())))
        });
    }
    is_enum_member(node).then(|| literal(&format!("\"#{}\"", plain_text(text, node))))
}

pub struct Conditions<'c, 'a, 's> {
    pub file: &'c File<'c, 'a, 's>,
}

impl<'s> Conditions<'_, '_, 's> {
    fn is_missing(&self, node: Node, state: &State) -> bool {
        let text = plain_text(self.file.text, node);
        state.missing.iter().any(|name| is_part_of(&text, name))
    }

    fn equality(&self, (left, right): (Node<'s>, Node<'s>), state: &State) -> Term {
        let text = self.file.text;
        if is_nullish(right) {
            return not(self.term(left, state));
        }
        if right.is("Literal") && matches!(plain_text(text, right).as_str(), "true" | "false") {
            let held = self.term(left, state);
            return if plain_text(text, right) == "true" {
                held
            } else {
                not(held)
            };
        }
        let shown = plain_text(text, left);
        let Some(value) = constant(text, right) else {
            let mut sides = [shown, plain_text(text, right)];
            sides.sort();
            return atom(&sides.join("==="));
        };
        if self.is_missing(left, state) {
            return literal("false");
        }
        if value.is_literal("0") && COUNTS.iter().any(|count| shown.ends_with(count)) {
            return not(atom(&shown));
        }
        Term::new("binary", Some("==="), vec![atom(&shown), value])
    }

    /// `left > right`, or `left >= right` when `equal`.
    fn relation(&self, (left, right): (Node<'s>, Node<'s>), equal: bool, state: &State) -> Term {
        let text = self.file.text;
        if self.is_missing(left, state) || self.is_missing(right, state) {
            return literal("false");
        }
        let (above, below) = (plain_text(text, left), plain_text(text, right));
        let is_count = |shown: &str| COUNTS.iter().any(|count| shown.ends_with(count));
        if is_count(&above) && below == if equal { "1" } else { "0" } {
            return atom(&above);
        }
        if is_count(&below) && above == if equal { "0" } else { "1" } {
            return not(atom(&below));
        }
        let side = |node: Node, shown: &str| {
            constant(text, node)
                .filter(|_| node.is("Literal"))
                .unwrap_or_else(|| atom(shown))
        };
        if left.is("Literal") || right.is("Literal") {
            let operator = if equal { ">=" } else { ">" };
            return Term::new("binary", Some(operator), vec![side(left, &above), side(right, &below)]);
        }
        if equal {
            not(atom(&format!("{below}>{above}")))
        } else {
            atom(&format!("{above}>{below}"))
        }
    }

    /// `left === right`, whichever side holds the plain value.
    fn compared(&self, left: Node<'s>, right: Node<'s>, state: &State) -> Term {
        let (left, right) = (bare(left), bare(right));
        let is_plain = left.is("Literal") || is_nullish(left) || (is_enum_member(left) && !right.is("Literal"));
        self.equality(if is_plain { (right, left) } else { (left, right) }, state)
    }

    /// The fact that a `switch` over `over` takes the case of `value`.
    pub fn matches(&self, over: Node<'s>, value: Node<'s>, state: &State) -> Rc<Fact> {
        let term = self.compared(over, value, state);
        let reads = self.reads(over).union(&self.reads(value)).cloned().collect();
        Fact::new(term, reads)
    }

    pub fn opposite(&self, fact: &Fact) -> Rc<Fact> {
        let term = not(fact.term.clone());
        Fact::new(term, fact.reads.clone())
    }

    fn binary(&self, node: Node<'s>, state: &State) -> Option<Term> {
        let (left, right) = (bare(node.node("left")?), bare(node.node("right")?));
        let operator = node.text("operator")?;
        if matches!(operator.as_ref(), "==" | "===" | "!=" | "!==") {
            let equal = self.compared(left, right, state);
            return Some(if operator.starts_with('!') { not(equal) } else { equal });
        }
        match operator.as_ref() {
            ">" => Some(self.relation((left, right), false, state)),
            ">=" => Some(self.relation((left, right), true, state)),
            "<" => Some(not(self.relation((left, right), true, state))),
            "<=" => Some(not(self.relation((left, right), false, state))),
            _ => None,
        }
    }

    /// The condition as a term, with what the run knows about missing results and its own answer put in.
    pub fn term(&self, node: Node<'s>, state: &State) -> Term {
        let node = bare(node);
        let inner = |field: &str| node.node(field).map(|child| self.term(child, state));
        let built = match node.kind() {
            "UnaryExpression" if node.text("operator").as_deref() == Some("!") => inner("argument").map(not),
            "LogicalExpression" if matches!(node.text("operator").as_deref(), Some("&&" | "||")) => {
                let operator = node.text("operator");
                inner("left")
                    .zip(inner("right"))
                    .map(|(left, right)| logical(operator.as_deref(), vec![left, right]))
            }
            "BinaryExpression" => self.binary(node, state),
            "CallExpression" if is_identifier(node.node("callee"), "Boolean") => {
                node.nodes("arguments").first().map(|value| self.term(*value, state))
            }
            "Literal" if matches!(plain_text(self.file.text, node).as_str(), "true" | "false") => {
                Some(literal(&plain_text(self.file.text, node)))
            }
            _ if is_nullish(node) => Some(literal("false")),
            _ if state.is_answered() && is_open_check(self.file, node) => Some(literal("true")),
            _ if self.is_missing(node, state) => Some(literal("false")),
            _ => None,
        };
        built.unwrap_or_else(|| atom(&plain_text(self.file.text, node)))
    }

    /// The names and members the condition reads, each member as a whole.
    pub fn reads(&self, node: Node<'s>) -> HashSet<String> {
        let is_part = |inner: Node| {
            inner.parent().is_some_and(|parent| {
                parent.is("MemberExpression")
                    && (parent.node("object") == Some(inner)
                        || (!parent.flag("computed") && parent.node("property") == Some(inner)))
            })
        };
        let read = |inner: &Node| {
            matches!(inner.kind(), "Identifier" | "MemberExpression") && (*inner == node || !is_part(*inner))
        };
        std::iter::once(node)
            .chain(node.subtree())
            .filter(read)
            .map(|inner| plain_text(self.file.text, inner))
            .collect()
    }

    pub fn fact(&self, node: Node<'s>, holds: bool, state: &State) -> Rc<Fact> {
        let term = self.term(node, state);
        let term = if holds { term } else { not(term) };
        Fact::new(term, self.reads(node))
    }

    /// Which way the condition goes for this run, when what it knows decides that.
    pub fn verdict(&self, node: Node<'s>, state: &State) -> Option<bool> {
        if node.end() - node.start() > LONGEST {
            return None;
        }
        self.settled(&self.term(node, state), &self.reads(node), state)
    }

    pub fn settled(&self, query: &Term, reads: &HashSet<String>, state: &State) -> Option<bool> {
        let shares = |fact: &&Rc<Fact>| !fact.reads.is_disjoint(reads);
        let known: Vec<&Rc<Fact>> = state.facts.iter().rev().filter(shares).take(MOST_USED).collect();
        if known.is_empty() && !any_node(query, &Term::is_boolean_literal) {
            return None;
        }
        let question = (known.iter().map(|fact| fact.id).collect(), key(query));
        if let Some(answer) = self.file.memory.verdicts.borrow().get(&question) {
            return *answer;
        }
        let terms: Vec<Term> = known.iter().rev().map(|fact| fact.term.clone()).collect();
        let answer = match solve_facts(&terms, query) {
            Verdict::True => Some(true),
            Verdict::False => Some(false),
            _ => None,
        };
        self.file.memory.verdicts.borrow_mut().insert(question, answer);
        answer
    }

    /// The fact that a name or member holds a value.
    pub fn held(&self, target: Node<'s>) -> Option<Rc<Fact>> {
        let shown = plain_text(self.file.text, target);
        let term = atom(&shown);
        Some(Fact::new(term, HashSet::from([shown])))
    }

    /// What an assignment of a plain value tells: `failed = true`, `let user;`, `const kind = 'a'`.
    pub fn assigned(&self, target: Node<'s>, value: Option<Node<'s>>) -> Option<Rc<Fact>> {
        let shown = plain_text(self.file.text, target);
        let named = || atom(&shown);
        let term = match value.map(bare) {
            None => not(named()),
            Some(value) if is_nullish(value) => not(named()),
            Some(value) if self.file.is_caught(value) => named(),
            Some(value) if matches!(value.kind(), "ObjectExpression" | "ArrayExpression" | "NewExpression") => named(),
            Some(value) if value.is("Literal") => match plain_text(self.file.text, value).as_str() {
                "true" => named(),
                "false" => not(named()),
                _ => Term::new("binary", Some("==="), vec![named(), constant(self.file.text, value)?]),
            },
            _ => return None,
        };
        Some(Fact::new(term, HashSet::from([shown])))
    }

    /// Whether the condition of the branch holds the returned expression, as in `return errors.isEmpty()`.
    pub fn repeats(&self, returned: Node<'s>, test: Node<'s>) -> bool {
        let state = State::default();
        let mut wanted = self.term(returned, &state);
        while wanted.is_not() {
            wanted = wanted.children.remove(0);
        }
        let mut pending = vec![self.term(test, &state)];
        while let Some(term) = pending.pop() {
            if wanted.kind != "literal" && term == wanted {
                return true;
            }
            pending.extend(term.children);
        }
        false
    }
}
