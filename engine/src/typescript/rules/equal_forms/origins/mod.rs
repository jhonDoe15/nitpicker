//! Where a value comes from in the file: through names, patterns, fields, functions and list methods, to an element
//! read or a list with holes that its type does not show.
mod places;
mod starts;

use super::Facts;
use super::conditions::{declared_function, is_promised_field};
use crate::typescript::rules::repeated_runs::{called_member, is_function, member_name};
use crate::typescript::rules::repeated_work::is_global;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::view::Node;
use places::{assigned_value, field_values, method_functions, written_values};
pub use places::{list_of_callback, returns_of, values_of};
use starts::{drops_missing, is_hole_write, makes_holes, starts_empty, takes_element};
use std::collections::HashSet;

/// Methods whose result has a hole, or an element that can be missing, where the list has one.
const KEEPERS: [&str; 9] = ["concat", "filter", "map", "reverse", "slice", "sort", "splice", "toReversed", "toSorted"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Question {
    /// The value can be missing.
    Missing,
    /// The list can have holes.
    Holes,
    /// An element of the list can be missing.
    Elements,
}

/// Follows a value to its origins. Each name, field and function is looked at once per question.
struct Search<'a> {
    facts: Facts<'a>,
    seen: HashSet<String>,
    /// While a value put into a list is followed. Its fields and values without a type are taken at their word there,
    /// since every list of a file would count as having missing elements otherwise.
    is_trusting: bool,
}

impl<'a> Search<'a> {
    fn any(&mut self, question: Question, nodes: impl IntoIterator<Item = Node<'a>>) -> bool {
        nodes.into_iter().any(|node| self.is(question, node))
    }

    fn enters(&mut self, question: Question, place: String) -> bool {
        self.seen.insert(format!("{question:?} {} {place}", self.is_trusting))
    }

    fn is(&mut self, question: Question, node: Node<'a>) -> bool {
        let part = |key: &str| node.node(key);
        match node.kind() {
            "TSNonNullExpression" | "TSAsExpression" | "TSTypeAssertion" => {
                let is_missing =
                    question == Question::Missing && (!self.is_trusting || drops_missing(self.facts, node));
                is_missing || self.any(question, part("expression"))
            }
            "TSSatisfiesExpression" | "ChainExpression" => self.any(question, part("expression")),
            "AwaitExpression" => self.any(question, part("argument")),
            "ConditionalExpression" => {
                self.any(question, [part("consequent"), part("alternate")].into_iter().flatten())
            }
            "LogicalExpression" => {
                let left = part("left")
                    .filter(|_| question != Question::Missing || node.text("operator").as_deref() == Some("&&"));
                self.any(question, [left, part("right")].into_iter().flatten())
            }
            "AssignmentExpression" => self.any(question, assigned_value(node)),
            "SequenceExpression" => self.any(question, node.nodes("expressions").pop()),
            "ArrayExpression" => self.is_in_written_list(question, node),
            "Identifier" => self.is_in_name(question, node),
            "MemberExpression" => self.is_in_member(question, node),
            "CallExpression" | "NewExpression" if question == Question::Holes && makes_holes(self.facts, node) => true,
            "CallExpression" => self.is_in_call(question, node),
            _ => false,
        }
    }

    fn is_in_written_list(&mut self, question: Question, list: Node<'a>) -> bool {
        match question {
            Question::Missing => false,
            Question::Holes => list.list("elements").contains(&None),
            Question::Elements => list.nodes("elements").into_iter().any(|element| match element.node("argument") {
                Some(spread) if element.is("SpreadElement") => self.is(Question::Elements, spread),
                _ => self.is_given(element),
            }),
        }
    }

    /// Whether a value put into a list can be missing. What a function of another file gives is taken at its word.
    fn is_given(&mut self, value: Node<'a>) -> bool {
        let is_foreign = value.is("CallExpression")
            && value
                .node("callee")
                .is_some_and(|callee| callee.is("Identifier") && declared_function(self.facts, callee).is_none());
        let was_trusting = std::mem::replace(&mut self.is_trusting, true);
        let is_missing = !is_foreign && self.is(Question::Missing, value);
        self.is_trusting = was_trusting;
        is_missing
    }

    fn is_in_name(&mut self, question: Question, name: Node<'a>) -> bool {
        let facts = self.facts;
        let Some(symbol) = variable_of(facts.scopes, name) else { return false };
        let definitions = facts.scopes.defs(symbol);
        let Some(first) = definitions.first() else { return false };
        if !self.enters(question, format!("name {}", first.name.start())) {
            return false;
        }
        let references = facts.scopes.references(symbol);
        definitions.iter().any(|definition| self.is_in_start(question, definition.name, definition.node))
            || self.any(question, written_values(facts, symbol))
            || references.iter().any(|reference| {
                (reference.write && question == Question::Missing && takes_element(reference.identifier))
                    || self.is_changed(question, reference.identifier)
            })
    }

    fn is_in_start(&mut self, question: Question, name: Node<'a>, declared: Node<'a>) -> bool {
        let is_missing = question == Question::Missing;
        let whole = declared.node("init").filter(|_| is_missing || declared.node("id") == Some(name));
        let default =
            name.parent().filter(|parent| parent.is("AssignmentPattern")).and_then(|parent| parent.node("right"));
        (is_missing && (takes_element(name) || starts_empty(declared) || self.is_in_element(name, declared)))
            || self.any(question, whole.into_iter().chain(default))
            || places::field_taken(name).is_some_and(|field| self.is_in_field(question, name, &field))
    }

    /// The parameter of a callback, or the name of a `for...of` loop, that stands for each element of a list.
    fn is_in_element(&mut self, name: Node<'a>, declared: Node<'a>) -> bool {
        let callback =
            name.parent().filter(|parent| is_function(*parent) && parent.nodes("params").first() == Some(&name));
        let list = callback.and_then(list_of_callback).or_else(|| places::list_of_loop(declared));
        list.is_some_and(|list| self.is(Question::Elements, list))
    }

    fn is_in_member(&mut self, question: Question, member: Node<'a>) -> bool {
        if question == Question::Missing && (member.flag("computed") || is_promised_field(self.facts, member)) {
            return true;
        }
        let Some(name) = member_name(member) else { return question == Question::Holes };
        self.is_in_field(question, member, &name)
    }

    /// Whether the file gives any field of this name such a value.
    fn is_in_field(&mut self, question: Question, near: Node<'a>, name: &str) -> bool {
        if (self.is_trusting && question == Question::Missing) || !self.enters(question, format!("field {name}")) {
            return false;
        }
        let mut fields = near.view.nodes().filter(|node| node.is("MemberExpression"));
        fields.any(|field| member_name(field).as_deref() == Some(name) && self.is_changed(question, field))
            || self.any(question, field_values(near, name))
    }

    /// Whether a list is changed in place so that it gets a hole or an element that can be missing.
    fn is_changed(&mut self, question: Question, list: Node<'a>) -> bool {
        match question {
            Question::Missing => false,
            Question::Holes => is_hole_write(self.facts, list),
            Question::Elements => places::added(list).into_iter().any(|value| self.is_given(value)),
        }
    }

    fn is_in_call(&mut self, question: Question, call: Node<'a>) -> bool {
        let Some(callee) = call.node("callee") else { return false };
        let functions = if callee.is("Identifier") {
            declared_function(self.facts, callee).into_iter().collect()
        } else {
            method_functions(callee)
        };
        if functions.is_empty() {
            return match called_member(call) {
                Some(member) => question != Question::Missing && self.is_kept(question, call, member),
                None => question == Question::Missing && callee.is("Identifier"),
            };
        }
        functions.into_iter().any(|function| self.is_in_result(question, function))
    }

    fn is_in_result(&mut self, question: Question, function: Node<'a>) -> bool {
        self.enters(question, format!("function {}", function.start())) && self.any(question, returns_of(function))
    }

    fn is_kept(&mut self, question: Question, call: Node<'a>, member: Node<'a>) -> bool {
        let (Some(object), Some(method)) = (member.node("object"), member_name(member)) else { return false };
        let arguments = call.nodes("arguments");
        let of_global = object.is("Identifier") && is_global(self.facts.scopes, object);
        if question == Question::Holes {
            let keeps = method != "filter" && KEEPERS.contains(&method.as_str());
            return keeps && self.any(question, std::iter::once(object).chain(arguments));
        }
        match (object.name().as_deref(), method.as_str()) {
            (Some("Array"), "from") if of_global => match arguments.as_slice() {
                [_, change] => self.is_made_by(*change),
                _ => self.any(question, arguments),
            },
            (Some("Promise"), "all") if of_global => self.any(question, arguments),
            (_, "map" | "flatMap") => arguments.first().is_some_and(|change| self.is_made_by(*change)),
            (_, "filter") if arguments.first().is_some_and(|test| self.is_presence_test(*test)) => false,
            (_, "concat") => self.any(question, std::iter::once(object).chain(arguments)),
            (_, method) => KEEPERS.contains(&method) && self.is(question, object),
        }
    }

    /// Whether the callback of `map` can give a missing value.
    fn is_made_by(&mut self, callback: Node<'a>) -> bool {
        let function = if is_function(callback) { Some(callback) } else { declared_function(self.facts, callback) };
        let Some(function) = function else { return false };
        self.enters(Question::Missing, format!("callback {}", function.start()))
            && returns_of(function).into_iter().any(|value| self.is_given(value))
    }

    /// `filter(Boolean)`, `filter((row) => row)`, `filter((row) => !!row)` or `filter((row) => row !== undefined)`.
    fn is_presence_test(&self, test: Node<'a>) -> bool {
        if test.name().as_deref() == Some("Boolean") {
            return is_global(self.facts.scopes, test);
        }
        let Some(name) = test.nodes("params").first().and_then(|first| first.name()) else { return false };
        let answers = returns_of(test);
        let [answer] = answers.as_slice() else { return false };
        let is_name = |node: Option<Node>| node.is_some_and(|node| node.name().as_deref() == Some(&*name));
        let is_missing_value = |node: Node| node.is_null_value() || self.facts.source(node) == "undefined";
        match answer.kind() {
            "UnaryExpression" => answer
                .node("argument")
                .is_some_and(|inner| inner.is("UnaryExpression") && is_name(inner.node("argument"))),
            "BinaryExpression" => {
                matches!(answer.text("operator").as_deref(), Some("!==" | "!="))
                    && is_name(answer.node("left"))
                    && answer.node("right").is_some_and(is_missing_value)
            }
            _ => is_name(Some(*answer)),
        }
    }
}

fn search<'a>(facts: Facts<'a>, question: Question, node: Node<'a>) -> bool {
    Search { facts, seen: HashSet::new(), is_trusting: false }.is(question, node)
}

/// Whether the type of a value hides that it can be missing: an element read, an assertion, a declaration that promises
/// a value it does not give, or what comes from one of these.
pub fn hides_missing<'a>(facts: Facts<'a>, node: Node<'a>) -> bool {
    search(facts, Question::Missing, node)
}

pub fn has_holes<'a>(facts: Facts<'a>, list: Node<'a>) -> bool {
    search(facts, Question::Holes, list)
}

/// Whether a callback can be given a missing element by the list it is called for.
pub fn takes_missing<'a>(facts: Facts<'a>, callback: Node<'a>) -> bool {
    list_of_callback(callback).is_some_and(|list| search(facts, Question::Elements, list))
}
