use super::variable::{called, holds, state};
use super::{Dates, Origin, Start};
use crate::typescript::failures::calls::view::{View, argument, method, view};
use crate::typescript::skipped_month::place::{Held, Place, class_around};
use crate::typescript::unrounded_cents::known::schema::key_name;
use oxc_ast::AstKind;
use oxc_ast::ast::{CallExpression, ClassElement, Expression, FormalParameter, MemberExpression};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;

const BOXES: [&str; 6] = ["ref", "shallowRef", "useRef", "signal", "writable", "useSignal"];
const EFFECTS: [&str; 4] = ["useEffect", "useLayoutEffect", "onMounted", "onMount"];

impl<'b> Dates<'_, 'b> {
    pub fn state(&self, call: &'b CallExpression<'b>, value: SymbolId, setter: Option<SymbolId>) -> Origin {
        let mut origin = self.initial(call);
        let filled = setter.is_some_and(|setter| {
            self.nodes.uses(setter).any(|used| {
                let (_, above) = self.nodes.above(used);
                let AstKind::CallExpression(set) = above else {
                    return false;
                };
                let nodes = self.nodes.semantic.nodes();
                let on_start = nodes.ancestor_kinds(used).any(|kind| {
                    matches!(kind, AstKind::CallExpression(call)
                        if called(call).is_some_and(|name| EFFECTS.contains(&name)))
                });
                on_start && argument(set, 0).is_some_and(|value| self.origin(value).start == Start::First)
            })
        });
        if filled {
            origin.start = Start::Hidden;
        }
        origin.held = Some(Held {
            place: Place::variable(value),
            setter,
        });
        origin
    }

    fn initial(&self, call: &'b CallExpression<'b>) -> Origin {
        let Some(value) = argument(call, 0) else {
            return Origin::plain(Start::Hidden);
        };
        match value.get_inner_expression() {
            Expression::ArrowFunctionExpression(function) => self.returned(function.node_id.get()),
            Expression::FunctionExpression(function) => self.returned(function.node_id.get()),
            value => self.origin(value),
        }
    }

    pub fn updated(&self, parameter: &'b FormalParameter<'b>) -> Option<Origin> {
        let function = self.nodes.function(parameter.node_id.get())?;
        let here = self.nodes.semantic.nodes().kind(function).span();
        let (_, AstKind::CallExpression(call)) = self.nodes.above(function) else {
            return None;
        };
        if argument(call, 0)?.get_inner_expression().span() != here {
            return None;
        }
        match view(&call.callee) {
            View::Name(name) => {
                let setter = self.nodes.symbol(name)?;
                let (value, second) = state(self.nodes.declarator(setter)?)?;
                (second == Some(setter)).then(|| self.variable(value))
            }
            View::Member(_) => match method(call)? {
                (object, "update") => self.signal(object),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn signal(&self, signal: &'b Expression<'b>) -> Option<Origin> {
        let place = Place::of(self.nodes, signal)?;
        let made = match (place.root, place.path.as_slice()) {
            (Some(symbol), []) => {
                if let Some((value, setter)) = state(self.nodes.declarator(symbol)?) {
                    return (value == symbol && setter != Some(symbol)).then(|| self.variable(symbol));
                }
                self.nodes.declarator(symbol)?.init.as_ref()
            }
            (None, [field]) => self.property(field, node_of(signal)?),
            _ => None,
        };
        let call = holds(made, &BOXES)?;
        Some(Origin {
            held: Some(Held { place, setter: None }),
            ..self.initial(call)
        })
    }

    fn property(&self, field: &str, near: NodeId) -> Option<&'b Expression<'b>> {
        let AstKind::Class(class) = self.nodes.semantic.nodes().kind(class_around(self.nodes, near)?) else {
            return None;
        };
        class.body.body.iter().find_map(|element| match element {
            ClassElement::PropertyDefinition(property) if key_name(&property.key).is_some_and(|key| key == field) => {
                property.value.as_ref()
            }
            _ => None,
        })
    }

    pub fn kept(&self, place: &Place, member: &'b MemberExpression<'b>) -> Option<Origin> {
        let at = member_node(member);
        let origin = match (place.root, place.path.as_slice()) {
            (Some(symbol), [only]) if only == "value" || only == "current" => {
                let call = holds(self.nodes.declarator(symbol)?.init.as_ref(), &BOXES)?;
                self.initial(call)
            }
            (None, [field]) => self.field(field, place, at)?,
            _ => return None,
        };
        let held = Some(Held {
            place: place.clone(),
            setter: None,
        });
        Some(self.after_days(Origin { held, ..origin }, place, at))
    }

    fn field(&self, field: &str, place: &Place, at: NodeId) -> Option<Origin> {
        if let Some(value) = self.property(field, at) {
            return Some(self.origin(value));
        }
        let uses = place.uses(self.nodes, at);
        let start = uses[..]
            .iter()
            .filter(|used| self.is_in_constructor(**used))
            .find_map(|used| self.written(*used));
        start.map(|value| self.origin(value))
    }

    fn is_in_constructor(&self, used: NodeId) -> bool {
        self.nodes
            .semantic
            .nodes()
            .ancestor_kinds(used)
            .any(|kind| matches!(kind, AstKind::MethodDefinition(method) if method.kind.is_constructor()))
    }
}

fn member_node(member: &MemberExpression) -> NodeId {
    match member {
        MemberExpression::StaticMemberExpression(member) => member.node_id.get(),
        MemberExpression::ComputedMemberExpression(member) => member.node_id.get(),
        MemberExpression::PrivateFieldExpression(member) => member.node_id.get(),
    }
}

fn node_of<'b>(expression: &'b Expression<'b>) -> Option<NodeId> {
    match view(expression) {
        View::Member(member) => Some(member_node(member)),
        View::Name(name) => Some(name.node_id.get()),
        _ => None,
    }
}
