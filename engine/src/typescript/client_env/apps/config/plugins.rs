//! Plugins of a bundler config that put variables into browser code.
use super::{Reader, literal};
use oxc_ast::ast::{Argument, Expression, ObjectPropertyKind};

impl<'b> Reader<'b> {
    /// The names an `EnvironmentPlugin` is given.
    fn listed(&mut self, arguments: &'b [Argument<'b>]) {
        for argument in arguments.iter().filter_map(Argument::as_expression) {
            match self.resolved(argument).get_inner_expression() {
                Expression::ArrayExpression(list) => {
                    for each in &list.elements {
                        match each.as_expression().and_then(literal) {
                            Some(name) => self.name(&name),
                            None => self.settings.is_unreadable = true,
                        }
                    }
                }
                Expression::ObjectExpression(_) => self.object(argument, 0),
                other => match literal(other) {
                    Some(name) => self.name(&name),
                    None => self.settings.is_unreadable = true,
                },
            }
        }
    }

    /// `replace(...)` of a package that swaps text, with names that come from elsewhere.
    fn is_open_replacement(&self, callee: &Expression, arguments: &'b [Argument<'b>]) -> bool {
        let Expression::Identifier(identifier) = callee.get_inner_expression() else {
            return false;
        };
        let source = self.nodes.symbol(identifier).and_then(|symbol| self.source(symbol));
        let shows_names = |argument: &'b Expression<'b>| match self.resolved(argument).get_inner_expression() {
            Expression::ObjectExpression(object) => object
                .properties
                .iter()
                .all(|property| matches!(property, ObjectPropertyKind::ObjectProperty(_))),
            _ => false,
        };
        source.is_some_and(|source| source.contains("replace"))
            && !arguments.iter().filter_map(Argument::as_expression).all(shows_names)
    }

    pub(super) fn plugin(&mut self, callee: &Expression<'b>, arguments: &'b [Argument<'b>]) {
        self.settings.is_unreadable |= self.is_open_replacement(callee, arguments);
        let called = match callee.get_inner_expression() {
            Expression::Identifier(identifier) => identifier.name.as_str(),
            Expression::StaticMemberExpression(member) => member.property.name.as_str(),
            _ => return,
        };
        match called {
            "DefinePlugin" => {
                if let Some(first) = arguments.first().and_then(Argument::as_expression) {
                    self.object(first, 0);
                }
            }
            "EnvironmentPlugin" => self.listed(arguments),
            "nodePolyfills" => self.settings.provides_process = true,
            "mergeConfig"
                if arguments
                    .iter()
                    .filter_map(Argument::as_expression)
                    .any(|each| self.is_taken(each)) =>
            {
                self.settings.is_unreadable = true;
            }
            _ => {}
        }
    }
}
