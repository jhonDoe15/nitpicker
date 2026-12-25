//! `shadowScopes` of `typescript/visitors/walk.ts`: where a local name hides an import, as the ranges knip collects
//! while it walks. knip reads parameters, `catch` bindings, loop bindings and plain declarations inside a block; a
//! destructured declaration, a class or a named function expression hides nothing, and only what the walk passed so
//! far counts.
use oxc_ast::ast::{BindingPattern, FormalParameter, FormalParameters};
use oxc_span::Span;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Scopes {
    open: Vec<Span>,
    hidden: HashMap<String, Vec<Span>>,
}

impl Scopes {
    /// `BlockStatement` and its exit; a function body is a block statement in knip's tree.
    pub(super) fn enter(&mut self, block: Span) {
        self.open.push(block);
    }

    pub(super) fn leave(&mut self) {
        self.open.pop();
    }

    pub(super) fn is_top_level(&self) -> bool {
        self.open.is_empty()
    }

    /// `_addShadow`: `name` is declared in the innermost open block.
    pub(super) fn declare(&mut self, name: &str) {
        if let Some(block) = self.open.last().copied() {
            self.hide(name, block);
        }
    }

    pub(super) fn hide(&mut self, name: &str, range: Span) {
        self.hidden.entry(name.to_string()).or_default().push(range);
    }

    /// `_addParamShadows`; knip does not read parameter properties (`constructor(private a)`).
    pub(super) fn hide_parameters(&mut self, parameters: &FormalParameters, body: Span) {
        for parameter in parameters.items.iter().filter(|parameter| !is_property(parameter)) {
            self.hide_pattern(&parameter.pattern, body);
        }
        if let Some(rest) = &parameters.rest {
            self.hide_pattern(&rest.rest.argument, body);
        }
    }

    /// `_collectBindingNames`.
    pub(super) fn hide_pattern(&mut self, pattern: &BindingPattern, range: Span) {
        match pattern {
            BindingPattern::BindingIdentifier(id) => self.hide(id.name.as_str(), range),
            BindingPattern::ObjectPattern(object) => {
                object
                    .properties
                    .iter()
                    .for_each(|property| self.hide_pattern(&property.value, range));
                object
                    .rest
                    .iter()
                    .for_each(|rest| self.hide_pattern(&rest.argument, range));
            }
            BindingPattern::ArrayPattern(array) => {
                array
                    .elements
                    .iter()
                    .flatten()
                    .for_each(|element| self.hide_pattern(element, range));
                array
                    .rest
                    .iter()
                    .for_each(|rest| self.hide_pattern(&rest.argument, range));
            }
            BindingPattern::AssignmentPattern(assigned) => self.hide_pattern(&assigned.left, range),
        }
    }

    pub(super) fn hides(&self, name: &str, at: u32) -> bool {
        self.hidden
            .get(name)
            .is_some_and(|ranges| ranges.iter().any(|range| range.start <= at && at <= range.end))
    }
}

fn is_property(parameter: &FormalParameter) -> bool {
    parameter.accessibility.is_some() || parameter.readonly || parameter.r#override
}
