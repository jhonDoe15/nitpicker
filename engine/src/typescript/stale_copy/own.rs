//! A component that picks a record and keeps a copy of it itself.
use super::child::derive::Sources;
use super::child::forms::{FOLLOWS, Forms, attribute, value_of};
use super::child::uses::Uses;
use super::child::{self, Copy, Kind, callee_name};
use super::mount::{self, Keys};
use super::parent::shown::Shown;
use super::parent::states::{Followed, State, States};
use super::parent::swaps::Site;
use super::said::Stale;
use crate::typescript::row_fetches::find::Module;
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, FunctionBody, JSXOpeningElement, Statement};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};

struct Own<'s, 'n, 'b> {
    module: Module<'b, 'b>,
    states: &'s States<'n, 'b>,
    component: NodeId,
    body: Span,
    statements: &'b [Statement<'b>],
}

impl<'b> Own<'_, '_, 'b> {
    fn site(&self, state: State, element: Span, shown: Shown<'b>, covers: bool) -> Site<'_, '_, 'b> {
        Site {
            module: self.module,
            states: self.states,
            component: self.component,
            followed: Followed {
                state,
                looked_up: false,
            },
            body: self.body,
            statements: self.statements,
            element,
            shown,
            covers,
        }
    }

    /// The functions of the component that set the picked state, and those that they call.
    fn setting(&self, state: State) -> Vec<Span> {
        let nodes = self.states.nodes;
        let mut found: Vec<Span> = nodes
            .uses(state.setter)
            .filter_map(|used| nodes.function(used).filter(|function| *function != self.component))
            .map(|function| nodes.semantic.nodes().kind(function).span())
            .collect();
        let mut at = 0;
        while at < found.len() {
            let called: Vec<Span> = nodes
                .names(found[at])
                .filter(|symbol| *symbol != state.value && *symbol != state.setter)
                .map(|symbol| nodes.declaration(symbol))
                .filter(|declared| {
                    let function = matches!(declared, AstKind::Function(_))
                        || matches!(declared, AstKind::VariableDeclarator(declarator)
                            if matches!(declarator.init, Some(Expression::ArrowFunctionExpression(_))));
                    function && self.body.contains_inclusive(declared.span())
                })
                .map(|declared| declared.span())
                .filter(|span| !found.contains(span))
                .collect();
            found.extend(called);
            at += 1;
        }
        found
    }

    fn is_picked(&self, state: State) -> bool {
        let site = self.site(state, Span::empty(0), Shown::always(), false);
        self.states.nodes.uses(state.setter).any(|used| site.sets_another(used))
    }

    /// A pick sets the copy as well, or hands the form its new values.
    fn follows(&self, copy: &Copy, picks: &[Span]) -> bool {
        let nodes = self.states.nodes;
        let inside = |span: Span| picks.iter().any(|pick| pick.contains_inclusive(span));
        match copy.state {
            Some((_, setter)) => nodes
                .uses(setter)
                .any(|used| inside(nodes.semantic.nodes().kind(used).span())),
            None => picks.iter().any(|pick| {
                nodes.within(*pick).any(|(_, kind)| {
                    matches!(kind, AstKind::CallExpression(call)
                        if callee_name(call).is_some_and(|name| FOLLOWS.contains(&name)))
                })
            }),
        }
    }

    /// The input tells the state what is typed into it.
    fn is_typed_into(&self, element: &JSXOpeningElement, setter: SymbolId) -> bool {
        let nodes = self.states.nodes;
        attribute(element, "onChange")
            .and_then(value_of)
            .is_some_and(|handler| nodes.names(handler.span()).any(|name| name == setter))
    }

    fn element(&self, copy: &Copy) -> Option<(NodeId, &'b JSXOpeningElement<'b>)> {
        self.states.nodes.within(copy.at).find_map(|(id, kind)| match kind {
            AstKind::JSXOpeningElement(element) if element.span == copy.at => Some((id, element)),
            _ => None,
        })
    }

    fn stale(&self, state: State, copy: &Copy) -> Option<Stale> {
        let nodes = self.states.nodes;
        let keys = Keys {
            picked: Some(state.value),
            covering: false,
        };
        let drawn = self.element(copy);
        let mut keeper = None;
        let mut covers = false;
        let mut shown = Shown::always();
        let mut own_form = false;
        if let Some((id, element)) = drawn {
            if keys.renews(nodes, element) || self.is_typed_into(element, state.setter) {
                return None;
            }
            let mount = mount::survives(self.module, nodes, id, self.component, &keys)?;
            keeper = mount.keeper;
            covers = mount.covers;
            shown = Shown::of(self.states, mount.anchor, self.body, self.statements, None);
            own_form = copy.kind == Kind::Ant && attribute(element, "form").is_some();
        }
        let span = drawn.map_or(Span::empty(0), |(id, _)| nodes.semantic.nodes().parent_kind(id).span());
        let picked = self.site(state, span, shown, covers).swapped()?;
        let name = nodes.semantic.scoping().symbol_name(state.value).to_string();
        let child = if copy.kind == Kind::State {
            "useState".to_string()
        } else {
            copy.label.clone()
        };
        let subject = format!("{}.{name}", copy.label);
        Some(Stale {
            at: copy.at,
            child,
            prop: name.clone(),
            value: name,
            setter: nodes.semantic.scoping().symbol_name(state.setter).to_string(),
            kind: copy.kind,
            through: None,
            copies: vec![copy.label.clone()],
            subject,
            empty: self.states.starts_empty(state),
            field: picked.field,
            keeper,
            key: None,
            own_form,
        })
    }

    fn of(&self, state: State) -> Vec<Stale> {
        if !self.is_picked(state) {
            return Vec::new();
        }
        let picks = self.setting(state);
        let nodes = self.states.nodes;
        let name = nodes.semantic.scoping().symbol_name(state.value).to_string();
        let uses = Uses {
            nodes,
            props: Sources::of_names(nodes, vec![(state.value, name)]),
            body: self.body,
            component: self.component,
        };
        let mut copies = child::states(&uses, self.statements);
        let forms = Forms {
            module: self.module,
            nodes,
            sources: &uses.props,
            body: self.body,
        };
        copies.extend(forms.copies(self.statements));
        copies
            .iter()
            .filter(|copy| copy.state.is_none_or(|(value, _)| value != state.value))
            .filter(|copy| !self.follows(copy, &picks))
            .filter_map(|copy| self.stale(state, copy))
            .collect()
    }
}

/// The copies that a component makes of its own picked record.
pub fn read<'b>(
    module: Module<'b, 'b>,
    states: &States<'_, 'b>,
    component: NodeId,
    body: &'b FunctionBody<'b>,
) -> Vec<Stale> {
    let own = Own {
        module,
        states,
        component,
        body: body.span,
        statements: &body.statements,
    };
    states.all.iter().flat_map(|state| own.of(*state)).collect()
}
