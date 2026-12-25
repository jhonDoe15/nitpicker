//! What a module does to its lists, its objects and the fields of its classes after they are made.
use super::module::{Module, key_name, literal};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::AssignmentOperator;
use std::collections::HashMap;

/// The part of a list or an object that is set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Whole,
    Key(String),
    /// An entry of a list, or a part that the code does not name.
    Any,
}

#[derive(Clone)]
pub struct Change<'b> {
    pub target: Target,
    /// What the part is set to; nothing when the code does not spell it out.
    pub value: Option<&'b Expression<'b>>,
}

impl Change<'_> {
    /// Whether it sets the property `name`, or without one an entry of the list.
    pub fn is_of(&self, name: Option<&str>) -> bool {
        match &self.target {
            Target::Whole => false,
            Target::Key(key) => name == Some(key.as_str()),
            Target::Any => true,
        }
    }
}

/// The value of `target = value`, also of `??=` and the like; one that is built from the old value is not known.
pub fn assigned<'b>(operator: AssignmentOperator, value: &'b Expression<'b>) -> Option<&'b Expression<'b>> {
    (operator == AssignmentOperator::Assign || operator.is_logical()).then_some(value)
}

fn is_object_assign(call: &CallExpression) -> bool {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return false;
    };
    member.property.name == "assign"
        && matches!(&member.object, Expression::Identifier(owner) if owner.name == "Object")
}

impl<'b> Module<'b> {
    /// The change that a use of a list, an object or a field makes to it.
    pub fn change(&self, id: NodeId) -> Option<Change<'b>> {
        let mut inner = self.kind(id).span();
        let mut target = Target::Whole;
        let (mut at, mut kind) = self.above(id);
        loop {
            let key = match kind {
                AstKind::StaticMemberExpression(member) if holds(member.object.span(), inner) => {
                    Target::Key(member.property.name.to_string())
                }
                AstKind::PrivateFieldExpression(member) if holds(member.object.span(), inner) => {
                    Target::Key(format!("#{}", member.field.name))
                }
                AstKind::ComputedMemberExpression(member) if holds(member.object.span(), inner) => {
                    literal(&member.expression).map_or(Target::Any, Target::Key)
                }
                _ => break,
            };
            let is_deeper = target != Target::Whole;
            target = if is_deeper { Target::Any } else { key };
            inner = kind.span();
            (at, kind) = self.above(at);
            if is_deeper {
                return self.set_at(kind, inner).map(|_| Change { target, value: None });
            }
        }
        if let AstKind::CallExpression(call) = kind {
            let is_changed = target == Target::Whole
                && is_object_assign(call)
                && call.arguments.first().is_some_and(|first| holds(first.span(), inner));
            return is_changed.then_some(Change {
                target: Target::Any,
                value: None,
            });
        }
        self.set_at(kind, inner).map(|value| Change { target, value })
    }

    /// The value that the node gives to its target `inner`, when it is one.
    fn set_at(&self, kind: AstKind<'b>, inner: Span) -> Option<Option<&'b Expression<'b>>> {
        match kind {
            AstKind::AssignmentExpression(set) => {
                holds(set.left.span(), inner).then(|| assigned(set.operator, &set.right))
            }
            AstKind::UpdateExpression(_)
            | AstKind::ArrayAssignmentTarget(_)
            | AstKind::AssignmentTargetRest(_)
            | AstKind::ObjectAssignmentTarget(_) => Some(None),
            AstKind::AssignmentTargetWithDefault(target) => holds(target.binding.span(), inner).then_some(None),
            AstKind::AssignmentTargetPropertyProperty(target) => holds(target.binding.span(), inner).then_some(None),
            AstKind::ForOfStatement(each) => holds(each.left.span(), inner).then_some(None),
            _ => None,
        }
    }

    pub fn changes(&self, symbol: SymbolId) -> impl Iterator<Item = Change<'b>> + '_ {
        self.uses(symbol).filter_map(|id| self.change(id))
    }

    /// The values that a use of a list adds to it by `push`, `unshift`, `splice`, `fill` or, for a set, `add`.
    pub fn added_at(&self, id: NodeId) -> Vec<&'b Expression<'b>> {
        let (member, AstKind::StaticMemberExpression(name)) = self.above(id) else {
            return Vec::new();
        };
        let AstKind::CallExpression(call) = self.above(member).1 else {
            return Vec::new();
        };
        let first = match name.property.name.as_str() {
            "push" | "unshift" | "add" | "fill" => 0,
            "splice" => 2,
            _ => return Vec::new(),
        };
        if !holds(call.callee.span(), name.span) || !holds(name.object.span(), self.kind(id).span()) {
            return Vec::new();
        }
        let given = call.arguments.iter().skip(first).filter_map(|argument| match argument {
            Argument::SpreadElement(spread) => Some(&spread.argument),
            other => other.as_expression(),
        });
        given.collect()
    }

    pub fn added(&self, symbol: SymbolId) -> Vec<&'b Expression<'b>> {
        self.uses(symbol).flat_map(|id| self.added_at(id)).collect()
    }
}

fn holds(outer: Span, inner: Span) -> bool {
    outer.contains_inclusive(inner)
}

/// A field, by where its class starts and its name.
pub type Field = (u32, String);

/// What the module says of the fields of its classes.
#[derive(Default)]
pub struct Fields<'b> {
    /// What each is set to where it is declared, by `this.name =`, or as a list that grows.
    values: HashMap<Field, Vec<Option<&'b Expression<'b>>>>,
    /// The parameters of a constructor that are fields too.
    pub parameters: HashMap<Field, SymbolId>,
    /// What `name` of any object other than `this` is set to.
    outside: HashMap<String, Vec<Option<&'b Expression<'b>>>>,
}

impl<'b> Fields<'b> {
    pub fn of(module: &Module<'b>) -> Fields<'b> {
        let mut fields = Fields::default();
        for node in module.semantic.nodes().iter() {
            let id = node.id();
            let class = || module.class_around(id).map(|class| class.span.start);
            match node.kind() {
                AstKind::PropertyDefinition(field) => {
                    if let (Some(class), Some(name), Some(value)) = (class(), key_name(&field.key), &field.value) {
                        fields.values.entry((class, name)).or_default().push(Some(value));
                    }
                }
                AstKind::FormalParameter(parameter) if parameter.accessibility.is_some() || parameter.readonly => {
                    if let (Some(class), Some(bound)) = (class(), parameter.pattern.get_binding_identifier())
                        && let Some(symbol) = bound.symbol_id.get()
                    {
                        fields.parameters.insert((class, bound.name.to_string()), symbol);
                    }
                }
                AstKind::StaticMemberExpression(member) => {
                    fields.used(module, id, &member.object, member.property.name.to_string());
                }
                AstKind::PrivateFieldExpression(member) => {
                    fields.used(module, id, &member.object, format!("#{}", member.field.name));
                }
                _ => {}
            }
        }
        fields
    }

    fn used(&mut self, module: &Module<'b>, id: NodeId, owner: &Expression, name: String) {
        let mut found: Vec<_> = module.added_at(id).into_iter().map(Some).collect();
        let change = module
            .change(id)
            .filter(|change| change.target == Target::Whole || change.is_of(None));
        found.extend(change.map(|change| change.value));
        if found.is_empty() {
            return;
        }
        match owner.get_inner_expression() {
            Expression::ThisExpression(_) => {
                if let Some(class) = module.class_around(id) {
                    self.values.entry((class.span.start, name)).or_default().extend(found);
                }
            }
            _ => self.outside.entry(name).or_default().extend(found),
        }
    }

    pub fn values(&self, field: &Field) -> &[Option<&'b Expression<'b>>] {
        self.values.get(field).map_or(&[], Vec::as_slice)
    }

    pub fn outside(&self, name: &str) -> &[Option<&'b Expression<'b>>] {
        self.outside.get(name).map_or(&[], Vec::as_slice)
    }
}
