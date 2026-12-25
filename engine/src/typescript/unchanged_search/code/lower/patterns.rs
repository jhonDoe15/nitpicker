//! The variables that patterns declare or write to, and the part of the value that each one takes.
use super::super::types::key_name;
use super::super::{From, Id, Kind, Part, Source, Symbol};
use super::Builder;
use oxc_ast::ast::{
    AssignmentTarget, AssignmentTargetMaybeDefault, AssignmentTargetProperty, BindingPattern, SimpleAssignmentTarget,
};
use oxc_span::GetSpan;

fn longer(path: &[Part], part: Part) -> Vec<Part> {
    path.iter().cloned().chain([part]).collect()
}

fn named(name: Option<String>) -> Part {
    name.map_or(Part::Rest, Part::Named)
}

/// What a pattern declares: its variables, and the values that stand in for missing parts.
#[derive(Default)]
pub struct Bound {
    pub symbols: Vec<Symbol>,
    pub defaults: Vec<Id>,
}

impl Builder<'_> {
    pub fn pattern(&mut self, pattern: &BindingPattern, from: Option<From>) -> Bound {
        let mut bound = Bound::default();
        self.bind(pattern, from, &[], &mut bound);
        bound
    }

    fn bind(&mut self, pattern: &BindingPattern, from: Option<From>, path: &[Part], bound: &mut Bound) {
        match pattern {
            BindingPattern::BindingIdentifier(identifier) => {
                let Some(symbol) = Self::bound(identifier) else { return };
                bound.symbols.push(symbol);
                if let Some(from) = from {
                    self.source(
                        symbol,
                        Source {
                            from,
                            path: path.to_vec(),
                        },
                    );
                }
            }
            BindingPattern::ObjectPattern(object) => {
                for property in &object.properties {
                    let part = named(key_name(&property.key).filter(|_| !property.computed));
                    if let Some(key) = property.key.as_expression().filter(|_| property.computed) {
                        bound.defaults.push(self.expression(key));
                    }
                    self.bind(&property.value, from, &longer(path, part), bound);
                }
                if let Some(rest) = &object.rest {
                    self.bind(&rest.argument, from, &longer(path, Part::Rest), bound);
                }
            }
            BindingPattern::ArrayPattern(array) => {
                for (index, element) in array.elements.iter().enumerate() {
                    if let Some(element) = element {
                        self.bind(element, from, &longer(path, Part::Item(index)), bound);
                    }
                }
                if let Some(rest) = &array.rest {
                    self.bind(&rest.argument, from, &longer(path, Part::Rest), bound);
                }
            }
            BindingPattern::AssignmentPattern(assignment) => {
                let default = self.expression(&assignment.right);
                bound.defaults.push(default);
                let before = bound.symbols.len();
                self.bind(&assignment.left, from, path, bound);
                for symbol in bound.symbols[before..].iter().copied() {
                    self.source(
                        symbol,
                        Source {
                            from: From::Value(default),
                            path: Vec::new(),
                        },
                    );
                }
            }
        }
    }

    /// Lowers the target of an assignment. `by` is the node that writes, and `from` what is written.
    pub fn target(&mut self, target: &AssignmentTarget, from: Option<From>, written: &mut Vec<Symbol>) -> Id {
        self.write_to(target, from, &[], written)
    }

    fn write_to(
        &mut self,
        target: &AssignmentTarget,
        from: Option<From>,
        path: &[Part],
        written: &mut Vec<Symbol>,
    ) -> Id {
        if let Some(simple) = target.as_simple_assignment_target() {
            let id = self.simple_target(simple);
            if let Kind::Name(symbol) = self.module.nodes[id].kind {
                written.push(symbol);
                if let Some(from) = from {
                    self.source(
                        symbol,
                        Source {
                            from,
                            path: path.to_vec(),
                        },
                    );
                }
            }
            return id;
        }
        let mut inner = Vec::new();
        match target {
            AssignmentTarget::ArrayAssignmentTarget(array) => {
                for (index, element) in array.elements.iter().enumerate() {
                    if let Some(element) = element {
                        inner.push(self.maybe_default(element, from, &longer(path, Part::Item(index)), written));
                    }
                }
                if let Some(rest) = &array.rest {
                    inner.push(self.write_to(&rest.target, from, &longer(path, Part::Rest), written));
                }
            }
            AssignmentTarget::ObjectAssignmentTarget(object) => {
                for property in &object.properties {
                    match property {
                        AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(short) => {
                            let id = self.name(&short.binding);
                            inner.push(id);
                            inner.extend(short.init.as_ref().map(|init| self.expression(init)));
                            if let (Kind::Name(symbol), Some(from)) = (&self.module.nodes[id].kind, from) {
                                let symbol = *symbol;
                                written.push(symbol);
                                let path = longer(path, Part::Named(short.binding.name.to_string()));
                                self.source(symbol, Source { from, path });
                            }
                        }
                        AssignmentTargetProperty::AssignmentTargetPropertyProperty(property) => {
                            let part = named(key_name(&property.name).filter(|_| !property.computed));
                            if let Some(key) = property.name.as_expression().filter(|_| property.computed) {
                                inner.push(self.expression(key));
                            }
                            inner.push(self.maybe_default(&property.binding, from, &longer(path, part), written));
                        }
                    }
                }
                if let Some(rest) = &object.rest {
                    inner.push(self.write_to(&rest.target, from, &longer(path, Part::Rest), written));
                }
            }
            _ => {}
        }
        self.add(Kind::Targets(inner), target.span())
    }

    fn maybe_default(
        &mut self,
        target: &AssignmentTargetMaybeDefault,
        from: Option<From>,
        path: &[Part],
        written: &mut Vec<Symbol>,
    ) -> Id {
        match target {
            AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(with) => {
                let default = self.expression(&with.init);
                let id = self.write_to(&with.binding, Some(From::Unknown), path, written);
                self.add(Kind::Targets(vec![id, default]), with.span)
            }
            other => match other.as_assignment_target() {
                Some(target) => self.write_to(target, from, path, written),
                None => self.other(target.span()),
            },
        }
    }

    pub fn simple_target(&mut self, target: &SimpleAssignmentTarget) -> Id {
        if let Some(member) = target.as_member_expression() {
            return self.member(member);
        }
        match target {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(identifier) => self.name(identifier),
            other => match other.get_expression() {
                Some(expression) => self.expression(expression),
                None => self.other(target.span()),
            },
        }
    }
}
