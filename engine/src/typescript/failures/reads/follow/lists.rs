//! What a list without items does with the calls that work on it, and the changes of items that never run.
use super::{Run, What};
use crate::typescript::failures::calls::view::{View, argument, method, view};
use crate::typescript::failures::calls::{Act, Called};
use crate::typescript::failures::reads::values::{Kind, Rebuilt, Value};
use crate::typescript::failures::signs::awaited::{function_body, is_awaited};
use crate::typescript::failures::signs::empty::Empty;
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, CallExpression, Expression, SimpleAssignmentTarget};
use oxc_span::Span;

const SAME_ITEMS: &[&str] = &[
    "slice",
    "sort",
    "reverse",
    "toSorted",
    "toReversed",
    "values",
    "keys",
    "entries",
    "flat",
];
pub(super) const EACH: &[&str] = &["map", "flatMap", "forEach"];
const KEEPS: &[&str] = &["not", "notIn", "NOT", "$nin", "$not", "$ne"];

impl<'b> Run<'_, 'b> {
    /// A method of the empty list.
    pub(super) fn of_list(&mut self, call: &'b CallExpression<'b>, object: &'b Expression<'b>, name: &str) -> Value {
        let list = Value::empty(Empty::List, true);
        match name {
            _ if EACH.contains(&name) => {
                if let Some(each) = argument(call, 0) {
                    self.skip_each(call, each);
                }
                if name == "forEach" {
                    Value::unknown()
                } else {
                    Value {
                        rebuilt: Some(Rebuilt::List),
                        ..list
                    }
                }
            }
            "filter" => Value {
                rebuilt: Some(Rebuilt::List),
                ..list
            },
            _ if SAME_ITEMS.contains(&name) => list,
            "some" | "includes" => Value::flag(false, true),
            "every" => Value::flag(true, true),
            "find" | "findLast" | "at" | "pop" | "shift" => Value::empty(Empty::Undefined, true),
            "push" | "unshift" => {
                self.arguments(&call.arguments);
                self.rebuild(object, Rebuilt::List);
                Value::unknown()
            }
            "concat" => {
                self.arguments(&call.arguments);
                Value::rebuilt(Rebuilt::List)
            }
            "reduce" => argument(call, 1).map_or_else(Value::unknown, |start| self.value(start)),
            _ => {
                self.arguments(&call.arguments);
                Value::unknown()
            }
        }
    }

    pub(super) fn skip_each(&mut self, call: &'b CallExpression<'b>, each: &'b Expression<'b>) {
        let list = method(call).map_or(call.span, |(list, _)| oxc_span::GetSpan::span(list));
        if let Some(body) = function_body(each) {
            self.skip(body, list);
        } else if matches!(view(each), View::Name(_) | View::Member(_)) && is_awaited(self.nodes, call) {
            let called = Called::named(each);
            if called.is_stored_change() {
                self.note(What::Skipped { called, list }, call.span.start);
            }
        }
    }

    /// The code in this place is for each item, and there is none.
    pub(super) fn skip(&mut self, region: Span, list: Span) {
        let nodes = self.nodes;
        for (_, kind) in nodes.within(region) {
            match kind {
                AstKind::CallExpression(call) => {
                    let called = Called::of(call, nodes.text(call.span));
                    if let Some((object, "push")) = method(call)
                        && let View::Name(list) = view(object)
                    {
                        self.counted.extend(nodes.symbol(list));
                    } else if called.is_stored_change() && self.uses_item(call.span, region) && is_awaited(nodes, call)
                    {
                        self.note(What::Skipped { called, list }, call.span.start);
                    }
                }
                AstKind::AssignmentExpression(set) => {
                    if let AssignmentTarget::AssignmentTargetIdentifier(name) = &set.left {
                        self.counted.extend(nodes.symbol(name));
                    }
                }
                AstKind::UpdateExpression(update) => {
                    if let SimpleAssignmentTarget::AssignmentTargetIdentifier(name) = &update.argument {
                        self.counted.extend(nodes.symbol(name));
                    }
                }
                _ => {}
            }
        }
    }

    /// The code in this place runs only if there are items: a call for all of them, or one for each.
    pub(super) fn skip_whole(&mut self, region: Span) {
        let nodes = self.nodes;
        for (_, kind) in nodes.within(region) {
            match kind {
                AstKind::ForOfStatement(each) if self.is_own_list(&each.right) => {
                    self.skip(each.span, oxc_span::GetSpan::span(&each.right));
                }
                AstKind::CallExpression(call) => self.skip_call(call),
                _ => {}
            }
        }
    }

    fn is_own_list(&self, list: &'b Expression<'b>) -> bool {
        let symbol = match view(list) {
            View::Name(name) => self.nodes.symbol(name),
            _ => None,
        };
        symbol
            .and_then(|symbol| self.known.get(&symbol))
            .is_some_and(|value| value.own && (value.is_list() || value.is_missing()))
    }

    fn skip_call(&mut self, call: &'b CallExpression<'b>) {
        if let Some((list, name)) = method(call)
            && EACH.contains(&name)
            && self.is_own_list(list)
            && let Some(each) = argument(call, 0)
        {
            return self.skip_each(call, each);
        }
        let nodes = self.nodes;
        let called = Called::of(call, nodes.text(call.span));
        let is_list = |value: &Value| value.own && value.is_list();
        let takes_all = nodes
            .names(call.span)
            .any(|name| self.known.get(&name).is_some_and(is_list));
        if called.is_stored_change() && takes_all && is_awaited(nodes, call) {
            self.note(
                What::Skipped {
                    called,
                    list: call.span,
                },
                call.span.start,
            );
        }
    }

    fn uses_item(&self, call: Span, region: Span) -> bool {
        let scoping = self.nodes.semantic.scoping();
        self.nodes
            .names(call)
            .any(|name| region.contains_inclusive(scoping.symbol_span(name)))
    }

    /// One call for all items, whose list of ids has nothing in it.
    pub(super) fn has_no_ids(&self, called: &Called, call: &'b CallExpression<'b>, given: &[Value]) -> bool {
        let stores = matches!(called.act, Some(Act::Store | Act::Patch));
        if !stores && given.first().is_some_and(|first| first.own && first.is_list()) {
            return true;
        }
        let nodes = self.nodes;
        called.act == Some(Act::Remove)
            && nodes.within(call.span).any(|(id, kind)| {
                let value = match kind {
                    AstKind::IdentifierReference(name) => nodes.symbol(name).and_then(|symbol| self.known.get(&symbol)),
                    AstKind::CallExpression(inner) if inner.span != call.span => self.worth.get(&inner.span),
                    _ => None,
                };
                value.is_some_and(|value| value.own && value.kind == Kind::Empty(Empty::List))
                    && self.picks(id, call.span)
            })
    }

    /// The list says which items are meant, and not which ones are to stay.
    fn picks(&self, id: oxc_semantic::NodeId, call: Span) -> bool {
        let nodes = self.nodes.semantic.nodes();
        let above = nodes.ancestors(id).map(|above| above.kind());
        let mut inside = above.take_while(|kind| oxc_span::GetSpan::span(kind) != call);
        !inside.any(|kind| match kind {
            AstKind::ObjectProperty(property) => KEEPS.iter().any(|name| property.key.is_specific_static_name(name)),
            AstKind::CallExpression(inner) => Called::named(&inner.callee).first_word() == "not",
            _ => false,
        })
    }
}
