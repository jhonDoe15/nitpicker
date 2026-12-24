//! Whether a value handed to a setter is another entry, and not a new version of the same one.
use super::rows::{handed_to, runs_with_row};
use super::states::{Followed, States};
use crate::typescript::row_fetches::find::Module;
use crate::typescript::stale_copy::child::callee_name;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, Expression, JSXAttribute, ObjectPropertyKind};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};

const MAX_DEPTH: usize = 6;
const ROWS: [&str; 5] = ["map", "flatMap", "forEach", "filter", "find"];
/// Words of an event that says which entry the reader wants.
const CHOICES: [&str; 5] = ["select", "selected", "pick", "choose", "row"];
/// Words of an event that does so too, unless the component shows the entry that is there now.
const VISITS: [&str; 4] = ["edit", "open", "view", "click"];
/// Words of an event that ends something, for which a setter is handed over to empty the state.
const ENDS: [&str; 8] = [
    "close", "cancel", "clear", "dismiss", "reset", "change", "remove", "delete",
];

pub struct Picks<'s, 'n, 'b> {
    pub module: Module<'b, 'b>,
    pub states: &'s States<'n, 'b>,
    pub followed: Followed,
}

impl<'b> Picks<'_, '_, 'b> {
    fn mentions(&self, region: Span) -> bool {
        self.states.reads(region).contains(&self.followed.state.value)
    }

    /// The argument picks another entry in place of the state's.
    pub fn is_another(&self, argument: &Expression<'b>) -> bool {
        if let Expression::ConditionalExpression(choice) = argument.get_inner_expression() {
            let tested = matches!(choice.test.get_inner_expression(), Expression::Identifier(name)
                if self.states.nodes.symbol(name) == Some(self.followed.state.value));
            return !tested && (self.is_another(&choice.consequent) || self.is_another(&choice.alternate));
        }
        if self.followed.looked_up {
            self.is_key(argument)
        } else {
            !self.mentions(argument.span()) && self.is_row(argument, 0)
        }
    }

    /// A key or place of an entry: anything that is not empty.
    fn is_key(&self, argument: &Expression<'b>) -> bool {
        match argument.get_inner_expression() {
            Expression::NullLiteral(_) | Expression::BooleanLiteral(_) => false,
            Expression::StringLiteral(text) => !text.value.is_empty(),
            Expression::Identifier(name) => {
                name.name != "undefined" && self.states.nodes.symbol(name) != Some(self.followed.state.value)
            }
            Expression::ObjectExpression(_) | Expression::ArrayExpression(_) => false,
            Expression::UnaryExpression(_) => false,
            _ => true,
        }
    }

    /// The value is an entry of a list, or is made from one.
    fn is_row(&self, value: &Expression<'b>, depth: usize) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        let deeper = |inner: &Expression<'b>| self.is_row(inner, depth + 1);
        match value.get_inner_expression() {
            Expression::Identifier(name) => {
                let Some(symbol) = self.states.nodes.symbol(name) else {
                    return false;
                };
                match self.states.nodes.declarator(symbol) {
                    Some(declarator) => declarator.init.as_ref().is_some_and(deeper),
                    None => self.is_row_parameter(symbol, depth + 1),
                }
            }
            Expression::StaticMemberExpression(member) => member.property.name == "original" || deeper(&member.object),
            Expression::AwaitExpression(waited) => deeper(&waited.argument),
            Expression::LogicalExpression(either) => deeper(&either.left) || deeper(&either.right),
            Expression::ComputedMemberExpression(_) => true,
            Expression::CallExpression(call) if matches!(callee_name(call), Some("find" | "at")) => true,
            Expression::CallExpression(call) => call.arguments.iter().filter_map(Argument::as_expression).any(deeper),
            Expression::ObjectExpression(object) => object.properties.iter().any(|property| match property {
                ObjectPropertyKind::ObjectProperty(property) => deeper(&property.value),
                ObjectPropertyKind::SpreadProperty(spread) => deeper(&spread.argument),
            }),
            _ => false,
        }
    }

    fn is_row_parameter(&self, symbol: SymbolId, depth: usize) -> bool {
        let nodes = self.states.nodes.semantic.nodes();
        let declared = self.states.nodes.semantic.scoping().symbol_declaration(symbol);
        let own = matches!(
            nodes.kind(declared),
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
        );
        let Some(function) = own.then_some(declared).or_else(|| self.states.nodes.function(declared)) else {
            return false;
        };
        let span = self.states.nodes.semantic.scoping().symbol_span(symbol);
        let parameters = match nodes.kind(function) {
            AstKind::Function(found) => &found.params,
            AstKind::ArrowFunctionExpression(found) => &found.params,
            _ => return false,
        };
        let Some(place) = parameters
            .items
            .iter()
            .position(|item| item.span.contains_inclusive(span))
        else {
            return false;
        };
        match self.states.nodes.above(function).1 {
            AstKind::CallExpression(call) if callee_name(call).is_some_and(|name| ROWS.contains(&name)) => {
                return place == 0;
            }
            AstKind::JSXExpressionContainer(_) => return self.is_choice(function),
            AstKind::ObjectProperty(property) => {
                let name = self.states.nodes.text(property.key.span());
                if name == "render" && place == 1 {
                    return true;
                }
                return handed_to(self.states.nodes, function)
                    .is_some_and(|(call, name)| runs_with_row(self.states, self.module, call, name, place));
            }
            _ => {}
        }
        let Some(name) = self.states.own_name(function) else {
            return false;
        };
        self.states
            .nodes
            .uses(name)
            .any(|used| match self.states.nodes.above(used).1 {
                AstKind::CallExpression(call) if call.callee.span().contains_inclusive(nodes.kind(used).span()) => {
                    let given = call.arguments.get(place).and_then(Argument::as_expression);
                    given.is_some_and(|given| self.is_row(given, depth + 1))
                }
                AstKind::JSXExpressionContainer(_) => self.is_choice(used),
                _ => false,
            })
    }

    fn attribute(&self, id: NodeId) -> Option<(NodeId, &'b JSXAttribute<'b>)> {
        let nodes = self.states.nodes.semantic.nodes();
        nodes.ancestor_ids(id).find_map(|above| match nodes.kind(above) {
            AstKind::JSXAttribute(attribute) => Some((above, attribute)),
            _ => None,
        })
    }

    /// The setter of a state that starts empty is handed to a component as a setter, so that is what fills the state.
    pub fn is_handed_over(&self, id: NodeId) -> bool {
        let Some((_, attribute)) = self.attribute(id) else {
            return false;
        };
        let setter = words(self.states.nodes.text(attribute.name.span()))
            .first()
            .is_some_and(|word| word == "set");
        setter && self.states.starts_empty(self.followed.state)
    }

    /// The function at a node is handed to a component as the event of picking an entry.
    pub fn is_choice(&self, id: NodeId) -> bool {
        let Some((at, attribute)) = self.attribute(id) else {
            return false;
        };
        let AstKind::JSXOpeningElement(element) = self.states.nodes.semantic.nodes().parent_kind(at) else {
            return false;
        };
        let plain = self
            .states
            .nodes
            .text(element.name.span())
            .starts_with(|first: char| first.is_ascii_lowercase());
        let words = words(self.states.nodes.text(attribute.name.span()));
        let has = |known: &[&str]| words.iter().any(|word| known.contains(&word.as_str()));
        let shows = element
            .attributes
            .iter()
            .any(|other| !other.span().contains_inclusive(attribute.span) && self.mentions(other.span()));
        !plain && !has(&ENDS) && (has(&CHOICES) || has(&VISITS) && !shows)
    }
}
