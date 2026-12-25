//! `createBindingResolver` of the refs rule: which variables hold refs and which name functions, keyed by variable
//! and read at a position, so a later assignment does not change what an earlier use meant.
use super::super::{defs_of, is_identifier, is_ref_name, variable};
use super::facts::{Binding, Facts};
use crate::typescript::rules::Context;
use crate::typescript::rules::react_x::{callee_name, is_api, unwrap};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;
use std::collections::HashMap;

#[derive(Clone, Copy)]
enum Bound<'v> {
    Variable(SymbolId),
    Function(Node<'v>),
    Ref,
    Unknown,
}

#[derive(Clone, Copy)]
struct Event<'v> {
    position: i64,
    value: Bound<'v>,
}

pub struct Resolver<'a, 's> {
    pub scopes: &'s Scopes<'a, 's>,
    bindings: HashMap<SymbolId, Vec<Event<'s>>>,
    members: HashMap<(SymbolId, String), Vec<Event<'s>>>,
    jsx_refs: Vec<SymbolId>,
}

/// `getLatestValue`: the last event at or before the position.
fn latest<'v>(events: Option<&Vec<Event<'v>>>, position: i64) -> Option<Event<'v>> {
    let mut found: Option<Event> = None;
    for event in events.into_iter().flatten() {
        if event.position <= position && found.is_none_or(|latest| event.position >= latest.position) {
            found = Some(*event);
        }
    }
    found
}

fn is_function_expression(node: Node) -> bool {
    node.is("FunctionExpression") || node.is("ArrowFunctionExpression")
}

impl<'a, 's> Resolver<'a, 's> {
    pub fn of(context: &Context, scopes: &'s Scopes<'a, 's>, facts: &Facts<'s>) -> Resolver<'a, 's> {
        let mut resolver = Resolver {
            scopes,
            bindings: HashMap::new(),
            members: HashMap::new(),
            jsx_refs: Vec::new(),
        };
        for binding in &facts.bindings {
            match binding {
                Binding::Function { id, node } => {
                    if let Some(symbol) = variable(scopes, *id) {
                        resolver.bindings.entry(symbol).or_default().push(Event {
                            position: -1,
                            value: Bound::Function(*node),
                        });
                    }
                }
                Binding::Identifier { id, position, value } => {
                    if let Some(symbol) = variable(scopes, *id) {
                        let value = resolver.value(context, *value);
                        resolver.bindings.entry(symbol).or_default().push(Event {
                            position: *position,
                            value,
                        });
                    }
                }
                Binding::Member {
                    object,
                    property,
                    position,
                    value,
                } => {
                    if let Some(symbol) = variable(scopes, *object) {
                        let value = resolver.value(context, *value);
                        resolver
                            .members
                            .entry((symbol, property.clone()))
                            .or_default()
                            .push(Event {
                                position: *position,
                                value,
                            });
                    }
                }
            }
        }
        resolver.jsx_refs = facts
            .jsx_refs
            .iter()
            .filter_map(|node| variable(scopes, *node))
            .collect();
        resolver
    }

    /// `getBindingValue`.
    fn value(&self, context: &Context, node: Node<'s>) -> Bound<'s> {
        let value = unwrap(node);
        if is_identifier(value, None) {
            return variable(self.scopes, value).map_or(Bound::Unknown, Bound::Variable);
        }
        if is_function_expression(value) {
            return Bound::Function(value);
        }
        let callee = value.node("callee").filter(|_| value.is("CallExpression"));
        if callee.is_some_and(|callee| {
            callee_name(value).as_deref() == Some("useRef") || is_api(context, unwrap(callee), "createRef")
        }) {
            return Bound::Ref;
        }
        let property = value
            .node("property")
            .filter(|property| value.is("MemberExpression") && is_identifier(*property, None));
        if property
            .and_then(|property| property.name())
            .is_some_and(|name| is_ref_name(&name))
        {
            return Bound::Ref;
        }
        Bound::Unknown
    }

    pub fn variable(&self, node: Node) -> Option<SymbolId> {
        variable(self.scopes, node)
    }

    /// `resolveRef`: the variable whose ref the name holds at the position.
    pub fn resolve_ref(&self, symbol: SymbolId, position: i64, seen: &mut Vec<SymbolId>) -> Option<SymbolId> {
        if seen.contains(&symbol) {
            return None;
        }
        seen.push(symbol);
        if self.jsx_refs.contains(&symbol) || is_ref_name(self.scopes.name(symbol)) {
            return Some(symbol);
        }
        let event = latest(self.bindings.get(&symbol), position)?;
        match event.value {
            Bound::Ref => Some(symbol),
            Bound::Variable(source) => self.resolve_ref(source, event.position, seen),
            _ => None,
        }
    }

    /// Not in eslint-react: a name that only looks like a ref, as its value comes from somewhere else: an import,
    /// or a call that is neither `useRef`/`createRef` nor a hook (`createApiRef({ id })`, a route reference).
    pub fn is_token(&self, symbol: SymbolId) -> bool {
        defs_of(self.scopes, symbol).into_iter().any(|definition| {
            if definition.kind == DefKind::ImportBinding {
                return true;
            }
            let Some(init) = definition
                .node
                .node("init")
                .filter(|_| definition.kind == DefKind::Variable)
                .map(unwrap)
            else {
                return false;
            };
            let name = callee_name(init)
                .filter(|_| init.is("CallExpression") || init.is("NewExpression"))
                .unwrap_or_default();
            let hook = name
                .strip_prefix("use")
                .is_some_and(|rest| rest.starts_with(|first: char| first.is_ascii_uppercase()));
            (init.is("CallExpression") || init.is("NewExpression")) && !hook && name != "createRef"
        })
    }

    /// `resolveFunction`.
    fn resolve_function(&self, symbol: SymbolId, position: i64, seen: &mut Vec<SymbolId>) -> Option<Node<'s>> {
        if seen.contains(&symbol) {
            return None;
        }
        seen.push(symbol);
        let event = latest(self.bindings.get(&symbol), position)?;
        match event.value {
            Bound::Function(node) => Some(node),
            Bound::Variable(source) => self.resolve_function(source, event.position, seen),
            _ => None,
        }
    }

    /// `resolveAliasTarget`: through `const combine = mergeRefs` to the variable it names.
    pub fn alias_target(&self, symbol: SymbolId, position: i64, seen: &mut Vec<SymbolId>) -> SymbolId {
        if seen.contains(&symbol) {
            return symbol;
        }
        seen.push(symbol);
        match latest(self.bindings.get(&symbol), position) {
            Some(Event {
                position,
                value: Bound::Variable(source),
            }) => self.alias_target(source, position, seen),
            _ => symbol,
        }
    }

    /// `resolveCallable`: the function a callee or callback stands for at the position.
    pub fn callable(&self, node: Node<'s>, position: i64) -> Option<Node<'s>> {
        let callee = unwrap(node);
        if is_function_expression(callee) {
            return Some(callee);
        }
        if is_identifier(callee, None) {
            return self.resolve_function(self.variable(callee)?, position, &mut Vec::new());
        }
        let property = callee
            .node("property")
            .filter(|property| callee.is("MemberExpression") && is_identifier(*property, None))?
            .name()?;
        let object = callee
            .node("object")
            .map(unwrap)
            .filter(|object| is_identifier(*object, None))?;
        let symbol = self.variable(object)?;
        let event = latest(self.members.get(&(symbol, property.into_owned())), position)?;
        match event.value {
            Bound::Function(node) => Some(node),
            Bound::Variable(source) => self.resolve_function(source, event.position, &mut Vec::new()),
            _ => None,
        }
    }

    /// `getRefTarget`: `Some(Some(ref))` for a known ref, `Some(None)` for `x.someRef.current`.
    pub fn ref_target(&self, member: Node) -> Option<Option<SymbolId>> {
        let object = unwrap(member.node("object")?);
        if is_identifier(object, None) {
            let symbol = self.variable(object)?;
            return self
                .resolve_ref(symbol, i64::from(member.start()), &mut Vec::new())
                .map(Some);
        }
        let property = object
            .node("property")
            .filter(|property| object.is("MemberExpression") && is_identifier(*property, None))?;
        property.name().is_some_and(|name| is_ref_name(&name)).then_some(None)
    }

    /// The nullish side of `getNullBranch`: `null`, `undefined` of the global scope, `void x`.
    pub fn is_nullish(&self, candidate: Node) -> bool {
        if candidate.is("Literal") {
            return candidate.is_null_value();
        }
        if candidate.is("UnaryExpression") && candidate.text("operator").as_deref() == Some("void") {
            return true;
        }
        if !is_identifier(candidate, Some("undefined")) {
            return false;
        }
        self.variable(candidate)
            .is_none_or(|symbol| defs_of(self.scopes, symbol).is_empty())
    }

    /// The checked side of `getNullBranch`: `ref.current` of this very ref.
    pub fn is_checked(&self, candidate: Node, identity: SymbolId) -> bool {
        candidate.is("MemberExpression")
            && candidate
                .node("property")
                .is_some_and(|property| is_identifier(property, Some("current")))
            && self.ref_target(candidate) == Some(Some(identity))
    }
}
