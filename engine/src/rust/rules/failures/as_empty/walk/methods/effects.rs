use super::super::state::{Event, Ran};
use super::super::values::{Value, What};
use super::super::{Start, Walk};
use crate::rust::rules::failures::as_empty::calls::fate::{fate, is_tail};
use crate::rust::rules::support::{arguments, callee, receiver};
use crate::wording::verbs::Act;

impl Walk<'_, '_> {
    pub fn effect(&mut self, node: u32, value: Value) -> Value {
        if self.state.is_over {
            return value;
        }
        if node == self.site.node {
            self.state.is_hit = true;
            return Value::due(match self.site.start {
                Start::Fails => What::Failed,
                Start::IsEmpty => What::Empty,
            });
        }
        let Some(called) = self.calls.at(node).filter(|_| self.state.is_hit) else {
            return value;
        };
        if called.changes_a_store() {
            let ran = Ran {
                fate: fate(self.view, node),
                because: self.state.because,
                takes_place: self.takes_place(node),
                gives_default: self.gives_default(called.call),
                loses: self.gives_built(node),
                repeats: !self.loops.is_empty(),
                called: (*called).clone(),
            };
            self.state.events.push(Event::Ran(std::rc::Rc::new(ran)));
        } else if called.act == Some(Act::Read) {
            self.state.events.push(Event::Read(called));
        }
        value
    }

    fn gives_default(&self, call: u32) -> bool {
        let given = arguments(self.view, call)
            .into_iter()
            .map(|given| self.view.text(given));
        let mut names = given.map(|text| text.trim_start_matches('&').trim_end_matches(".clone()"));
        names.any(|name| self.state.get(name).is(What::Empty))
    }

    fn gives_built(&self, node: u32) -> bool {
        let view = self.view;
        view.below(node).any(|inner| match view.kind(inner) {
            "identifier" | "shorthand_field_initializer" => self.state.get(view.text(inner)).is(What::Built),
            "base_field_initializer" | "binary_expression" => view.below(inner).any(|name| {
                let is_sum = view.kind(inner) == "binary_expression" && !["+", "-"].contains(&view.marks(inner));
                view.kind(name) == "identifier" && !is_sum && self.state.get(view.text(name)).is(What::Empty)
            }),
            _ => false,
        })
    }

    fn takes_place(&self, node: u32) -> bool {
        let view = self.view;
        let mut at = node;
        while let Some(outer) = view.parent(at) {
            match view.kind(outer) {
                "function_item" | "return_expression" => return true,
                "let_declaration" => return self.is_whole(outer) || self.is_given_later(outer),
                "assignment_expression" => {
                    let left = view.field(outer, "left").map_or("", |left| view.text(left));
                    return self.state.get(left).due;
                }
                "arguments" => {
                    let call = view.parent(outer);
                    let name = call.and_then(|call| callee(view, call)).unwrap_or_default();
                    if !["Ok", "Some", "Json", "new"].contains(&name) {
                        return false;
                    }
                }
                "block" if !is_tail(view, at) => return false,
                "field_expression" => {
                    let is_method = view.parent(outer).is_some_and(|call| receiver(view, call) == Some(at));
                    if !is_method {
                        return false;
                    }
                }
                "expression_statement" if view.text(outer).ends_with(';') => return false,
                "for_expression" | "while_expression" | "loop_expression" | "closure_expression" => return false,
                _ => {}
            }
            at = outer;
        }
        false
    }

    fn is_whole(&self, declaration: u32) -> bool {
        let because = self.state.because;
        because.is_some_and(|because| self.view.below(declaration).contains(&because))
    }

    fn is_given_later(&self, declaration: u32) -> bool {
        let view = self.view;
        let Some(name) = view.field(declaration, "pattern").map(|pattern| view.text(pattern)) else {
            return false;
        };
        let name = name.trim_start_matches("mut ");
        let Some(block) = view.parent(declaration) else {
            return false;
        };
        let last = view.children(block).last().copied().filter(|last| *last != declaration);
        last.filter(|last| is_tail(view, *last) || view.text(*last).starts_with("return"))
            .is_some_and(|last| {
                let text = view.text(last).trim_start_matches("return ").trim_end_matches(';');
                let given = text
                    .trim_start_matches("Ok(")
                    .trim_start_matches("Some(")
                    .trim_end_matches(')');
                given == name
            })
    }
}
