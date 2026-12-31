//! What sets another value of a state while a child that got the first one is still there.
use super::picks::Picks;
use super::rows::{drawn_at, handed_to, runs_with_row};
use super::shown::{Shown, returns};
use super::states::{Followed, Set, States, Writes};
use crate::typescript::row_fetches::find::Module;
use crate::typescript::stale_copy::child::{callee_name, is_look};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression, JSXAttributeItem, JSXOpeningElement, Statement};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};

const MAX_DEPTH: usize = 3;

enum Trigger {
    /// The attribute of an element that runs it.
    Event(NodeId),
    /// A call that gets the callback and draws the control itself.
    Call(NodeId),
    Effect,
}

pub struct Site<'s, 'n, 'b> {
    pub module: Module<'b, 'b>,
    pub states: &'s States<'n, 'b>,
    pub component: NodeId,
    pub followed: Followed,
    pub body: Span,
    pub statements: &'b [Statement<'b>],
    /// The element that renders the child.
    pub element: Span,
    pub shown: Shown<'b>,
    /// The child or something around it lies over the page.
    pub covers: bool,
}

/// How a parent picks the next record.
pub struct Picked {
    /// The field that the rows use as their key.
    pub field: Option<String>,
}

fn literal(argument: &Argument) -> Set {
    match argument {
        Argument::BooleanLiteral(flag) => Set::Flag(flag.value),
        Argument::NullLiteral(_) => Set::Flag(false),
        Argument::Identifier(name) if name.name == "undefined" => Set::Flag(false),
        Argument::StringLiteral(text) => text
            .value
            .as_str()
            .map_or(Set::Unknown, |text| Set::Text(text.to_string())),
        _ => Set::Unknown,
    }
}

impl<'b> Site<'_, '_, 'b> {
    /// The function goes no further while the state holds something.
    fn is_guarded(&self, function: NodeId, at: u32) -> bool {
        let statements = match self.states.nodes.semantic.nodes().kind(function) {
            AstKind::Function(found) => found.body.as_ref().map(|body| &body.statements),
            AstKind::ArrowFunctionExpression(found) => found.get_function_body().map(|body| &body.statements),
            _ => None,
        };
        let holds = |test: &Expression| {
            matches!(test.get_inner_expression(), Expression::Identifier(name)
                if self.states.nodes.symbol(name) == Some(self.followed.state.value))
        };
        statements.is_some_and(|statements| {
            let before = statements.iter().take_while(|statement| statement.span().end <= at);
            before.into_iter().any(|statement| match statement {
                Statement::IfStatement(branch) => returns(&branch.consequent) && holds(&branch.test),
                _ => false,
            })
        })
    }

    /// What the function sets other states to.
    fn writes(&self, function: NodeId, writes: &mut Writes) {
        let span = self.states.nodes.semantic.nodes().kind(function).span();
        for state in &self.states.all {
            if state.value == self.followed.state.value {
                continue;
            }
            for used in self.states.nodes.uses(state.setter) {
                let at = self.states.nodes.semantic.nodes().kind(used).span();
                if let AstKind::CallExpression(call) = self.states.nodes.above(used).1
                    && span.contains_inclusive(at)
                    && let Some(first) = call.arguments.first()
                {
                    writes.entry(state.value).or_default().push(literal(first));
                }
            }
        }
    }

    /// What runs the code at a node, and what it sets on the way.
    fn triggers(&self, id: NodeId, depth: usize, seen: &mut Vec<SymbolId>, writes: &mut Writes) -> Vec<Trigger> {
        let nodes = self.states.nodes.semantic.nodes();
        let start = nodes.kind(id).span().start;
        for above in nodes.ancestor_ids(id) {
            match nodes.kind(above) {
                AstKind::JSXAttribute(_) => return vec![Trigger::Event(above)],
                AstKind::CallExpression(call) if callee_name(call).is_some_and(|name| name.ends_with("Effect")) => {
                    return vec![Trigger::Effect];
                }
                AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => {
                    if above == self.component || self.is_guarded(above, start) {
                        return Vec::new();
                    }
                    self.writes(above, writes);
                    if let Some((call, name)) = handed_to(self.states.nodes, above)
                        && runs_with_row(self.states, self.module, call, name, 0)
                    {
                        return vec![Trigger::Call(call)];
                    }
                    if let Some(name) = self.states.own_name(above) {
                        if depth >= MAX_DEPTH || seen.contains(&name) {
                            return Vec::new();
                        }
                        seen.push(name);
                        let uses = self.states.nodes.uses(name);
                        return uses
                            .flat_map(|used| self.triggers(used, depth + 1, seen, writes))
                            .collect();
                    }
                }
                _ => {}
            }
        }
        Vec::new()
    }

    /// The call lists rows that a filter leaves only while the state is empty.
    fn lists_only_while_empty(&self, call: &CallExpression) -> bool {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return false;
        };
        let Expression::CallExpression(filter) = member.object.get_inner_expression() else {
            return false;
        };
        let test = filter.arguments.first().and_then(Argument::as_expression);
        let Some(Expression::ArrowFunctionExpression(arrow)) = test else {
            return false;
        };
        let body = arrow.get_expression().map(Expression::get_inner_expression);
        callee_name(filter) == Some("filter")
            && matches!(body, Some(Expression::UnaryExpression(not))
                if matches!(not.argument.get_inner_expression(), Expression::Identifier(name)
                    if self.states.nodes.symbol(name) == Some(self.followed.state.value)))
    }

    /// The control, or something around it, is switched off or hidden for some values of the state.
    fn is_off(&self, control: NodeId) -> bool {
        let nodes = self.states.nodes.semantic.nodes();
        let switches = |element: &JSXOpeningElement| {
            element.attributes.iter().any(|other| {
                let JSXAttributeItem::Attribute(other) = other else {
                    return false;
                };
                let hides = match self.states.nodes.text(other.name.span()) {
                    "disabled" | "aria-disabled" | "hidden" | "inert" => true,
                    "className" | "style" => {
                        let text = self.states.nodes.text(other.span);
                        ["hidden", "none", "invisible"].iter().any(|word| text.contains(word))
                    }
                    _ => false,
                };
                hides && self.states.reads(other.span).contains(&self.followed.state.value)
            })
        };
        let emptied = nodes
            .ancestor_kinds(control)
            .any(|above| matches!(above, AstKind::CallExpression(call) if self.lists_only_while_empty(call)));
        emptied
            || nodes
                .ancestor_kinds(control)
                .take_while(|above| self.body.contains_inclusive(above.span()))
                .any(|above| matches!(above, AstKind::JSXElement(around) if switches(&around.opening_element)))
    }

    /// The control drawn at a node can be used while the child is on screen.
    fn is_usable_at(&self, control: NodeId) -> bool {
        if self
            .element
            .contains_inclusive(self.states.nodes.semantic.nodes().kind(control).span())
            || self.is_off(control)
        {
            return false;
        }
        let shown = Shown::of(self.states, control, self.body, self.statements, None);
        self.shown.when.is_empty() || !self.covers && shown.is_beside(&self.shown)
    }

    fn is_usable(&self, node: NodeId) -> bool {
        drawn_at(self.states.nodes, node, self.body)
            .into_iter()
            .any(|drawn| self.is_usable_at(drawn))
    }

    /// The child is still there after a pick.
    fn stays(&self, writes: &Writes) -> bool {
        let scoping = self.states.nodes.semantic.scoping();
        let decides = |symbol: SymbolId| {
            self.states.all.iter().any(|other| other.value == symbol) || is_look(scoping.symbol_name(symbol))
        };
        let own = self.followed.state.value;
        !self.shown.aside
            && self.shown.returned.is_some()
            && self.shown.when.iter().all(|condition| {
                let others = condition.reads.iter().any(|symbol| *symbol != own && decides(*symbol));
                !others || condition.holds_after(self.states, own, writes)
            })
    }

    /// The code at a use of the setter picks another value.
    pub fn sets_another(&self, used: NodeId) -> bool {
        let picks = Picks {
            module: self.module,
            states: self.states,
            followed: self.followed,
        };
        match self.states.nodes.above(used).1 {
            AstKind::CallExpression(call)
                if call
                    .callee
                    .span()
                    .contains_inclusive(self.states.nodes.semantic.nodes().kind(used).span()) =>
            {
                let argument = call.arguments.first().and_then(|argument| argument.as_expression());
                argument.is_some_and(|argument| picks.is_another(argument))
            }
            AstKind::JSXExpressionContainer(_) => {
                picks.is_choice(used) || self.shown.when.is_empty() && picks.is_handed_over(used)
            }
            _ => false,
        }
    }

    /// The `key` that the rows around a pick use, as a field of the row.
    fn field(&self, used: NodeId) -> Option<String> {
        let nodes = self.states.nodes.semantic.nodes();
        nodes.ancestor_ids(used).find_map(|above| {
            let params = match nodes.kind(above) {
                AstKind::ArrowFunctionExpression(found) => &found.params,
                _ => return None,
            };
            let row = params.items.first()?.pattern.get_binding_identifier()?.name.as_str();
            let written = format!("key={{{row}.");
            let text = self.states.nodes.text(nodes.kind(above).span());
            let rest = &text[text.find(&written)? + written.len()..];
            let field: String = rest
                .chars()
                .take_while(|next| next.is_alphanumeric() || *next == '_')
                .collect();
            (rest[field.len()..].starts_with('}') && !field.is_empty()).then_some(field)
        })
    }

    pub fn swapped(&self) -> Option<Picked> {
        let uses: Vec<NodeId> = self
            .states
            .nodes
            .uses(self.followed.state.setter)
            .filter(|used| self.sets_another(*used))
            .collect();
        let mut field = None;
        let mut found = false;
        for used in uses {
            let mut writes = Writes::new();
            let triggers = self.triggers(used, 0, &mut Vec::new(), &mut writes);
            let swaps = !triggers.is_empty()
                && self.stays(&writes)
                && triggers.into_iter().any(|trigger| match trigger {
                    Trigger::Event(attribute) => self.is_usable(attribute),
                    Trigger::Call(call) => self.is_usable(call),
                    Trigger::Effect => self.shown.when.is_empty(),
                });
            if swaps {
                found = true;
                field = field.or_else(|| self.field(used));
            }
        }
        found.then_some(Picked { field })
    }
}
