//! Whether whole lines of the kept text go to `JSON.parse`, directly or through functions of the same file.
use super::super::sources::{Place, Sources, argument, method, separator};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, AssignmentTarget, CallExpression, Expression, IdentifierReference};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;

const MAX_DEPTH: usize = 5;

fn is_line_end(expression: &Expression) -> bool {
    separator(expression).is_some_and(|found| found == "\n" || found == "\r\n")
}

struct Lines<'s, 'b> {
    sources: &'s Sources<'b>,
    place: &'s Place,
}

impl<'b> Lines<'_, 'b> {
    /// One line, as it is or trimmed.
    fn one(&self, expression: &'b Expression<'b>, depth: usize) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        match self.sources.unchanged(expression) {
            Expression::CallExpression(call) => self.cut_off(call),
            Expression::Identifier(name) => self.named(name, depth, false),
            _ => false,
        }
    }

    /// A list of lines.
    fn many(&self, expression: &'b Expression<'b>, depth: usize) -> bool {
        if depth > MAX_DEPTH {
            return false;
        }
        match expression.get_inner_expression() {
            Expression::Identifier(name) => self.named(name, depth, true),
            Expression::CallExpression(call) => match method(call) {
                Some(("split", object)) => {
                    self.sources.is_whole(object, self.place) && argument(call, 0).is_some_and(is_line_end)
                }
                Some(("filter", object)) => self.many(object, depth + 1),
                _ => false,
            },
            _ => false,
        }
    }

    /// `kept.slice(0, end)` or `kept.toString('utf8', 0, end)`, where `end` is where a line ends.
    fn cut_off(&self, call: &'b CallExpression<'b>) -> bool {
        let Some((name, object)) = method(call) else { return false };
        let from = match name {
            "slice" | "substring" | "subarray" => 0,
            "toString" => 1,
            _ => return false,
        };
        let starts = matches!(argument(call, from), Some(Expression::NumericLiteral(start)) if start.value == 0.0);
        starts
            && self.sources.is_whole(object, self.place)
            && argument(call, from + 1).is_some_and(|end| self.ends_a_line(end))
    }

    fn ends_a_line(&self, end: &'b Expression<'b>) -> bool {
        match end {
            Expression::BinaryExpression(sum) => self.ends_a_line(sum.left.get_inner_expression()),
            Expression::Identifier(name) => self.values(name).into_iter().any(|value| self.finds_line_end(value)),
            Expression::StaticMemberExpression(member) if member.property.name == "index" => {
                let Expression::Identifier(name) = &member.object else { return false };
                self.values(name).into_iter().any(|value| self.finds_line_end(value))
            }
            _ => false,
        }
    }

    fn finds_line_end(&self, value: &'b Expression<'b>) -> bool {
        let Expression::CallExpression(call) = value.get_inner_expression() else { return false };
        match method(call) {
            Some(("indexOf", object)) => {
                self.sources.is_whole(object, self.place) && argument(call, 0).is_some_and(is_line_end)
            }
            Some(("exec", pattern)) => is_line_end(pattern),
            _ => false,
        }
    }

    /// What a variable is declared with and set to.
    fn values(&self, name: &IdentifierReference) -> Vec<&'b Expression<'b>> {
        let Some(symbol) = self.sources.nodes.symbol(name) else { return Vec::new() };
        let declared = self.sources.nodes.declarator(symbol).and_then(|declarator| declarator.init.as_ref());
        let set = self.sources.nodes.uses(symbol).filter_map(|id| {
            let nodes = self.sources.nodes.semantic.nodes();
            match nodes.parent_kind(id) {
                AstKind::AssignmentExpression(set) => match &set.left {
                    AssignmentTarget::AssignmentTargetIdentifier(target) if target.span == nodes.kind(id).span() => {
                        Some(&set.right)
                    }
                    _ => None,
                },
                _ => None,
            }
        });
        declared.into_iter().chain(set).collect()
    }

    fn named(&self, name: &IdentifierReference, depth: usize, list: bool) -> bool {
        let Some(symbol) = self.sources.nodes.symbol(name) else { return false };
        let holds = |value: &'b Expression<'b>| match list {
            true => self.many(value, depth + 1),
            false => self.one(value, depth + 1),
        };
        if self.values(name).into_iter().any(holds) {
            return true;
        }
        !list && (self.is_item(symbol, depth) || self.is_passed_one(symbol, depth))
    }

    /// The variable of `for (const line of lines)`, or what `lines.forEach` hands on.
    fn is_item(&self, symbol: SymbolId, depth: usize) -> bool {
        let nodes = self.sources.nodes.semantic.nodes();
        let declared = self.sources.nodes.semantic.scoping().symbol_declaration(symbol);
        nodes.ancestor_ids(declared).take(4).any(|above| match nodes.kind(above) {
            AstKind::ForOfStatement(each) => self.many(&each.right, depth + 1),
            AstKind::CallExpression(call) => method(call).is_some_and(|(name, list)| {
                matches!(name, "forEach" | "map" | "flatMap") && self.many(list, depth + 1)
            }),
            _ => false,
        })
    }

    /// A parameter that is handed a line by a call in the file.
    fn is_passed_one(&self, symbol: SymbolId, depth: usize) -> bool {
        let Some((name, position)) = self.parameter(symbol) else { return false };
        self.sources.index.calls.iter().copied().any(|call| {
            let called = match call.callee.get_inner_expression() {
                Expression::Identifier(found) => found.name == name,
                _ => method(call)
                    .is_some_and(|(found, object)| found == name && matches!(object, Expression::ThisExpression(_))),
            };
            called
                && call
                    .arguments
                    .get(position)
                    .and_then(Argument::as_expression)
                    .is_some_and(|line| self.one(line, depth + 1))
        })
    }

    /// The name of the function a parameter belongs to, and where it stands.
    fn parameter(&self, symbol: SymbolId) -> Option<(&'b str, usize)> {
        let nodes = self.sources.nodes.semantic.nodes();
        let declared = self.sources.nodes.semantic.scoping().symbol_declaration(symbol);
        let parameter: NodeId = [declared]
            .into_iter()
            .chain(nodes.ancestor_ids(declared))
            .find(|id| matches!(nodes.kind(*id), AstKind::FormalParameter(_)))?;
        let list = nodes.parent_node(parameter);
        let AstKind::FormalParameters(parameters) = list.kind() else { return None };
        let position = parameters.items.iter().position(|each| each.span == nodes.kind(parameter).span())?;
        let function = nodes.parent_node(list.id());
        let name = match (function.kind(), nodes.parent_kind(function.id())) {
            (AstKind::Function(function), _) if function.id.is_some() => function.id.as_ref()?.name.as_str(),
            (_, AstKind::MethodDefinition(method)) => self.sources.nodes.text(method.key.span()),
            (_, AstKind::VariableDeclarator(declarator)) => declarator.id.get_binding_identifier()?.name.as_str(),
            _ => return None,
        };
        Some((name, position))
    }
}

/// Whether the code says the parsed value is only numbers and booleans, so the line is short.
fn is_short_value<'b>(sources: &Sources<'b>, call: &'b CallExpression<'b>) -> bool {
    let written = match sources.nodes.semantic.nodes().parent_kind(call.node_id()) {
        AstKind::TSAsExpression(cast) => Some(&cast.type_annotation),
        AstKind::VariableDeclarator(into) => into.type_annotation.as_deref().map(|written| &written.type_annotation),
        _ => None,
    };
    written.is_some_and(|written| sources.holds_only_numbers(written))
}

pub fn parses_lines<'b>(sources: &Sources<'b>, place: &Place) -> bool {
    let lines = Lines { sources, place };
    sources.index.calls.iter().copied().any(|call| {
        sources.is_json_parse(call)
            && !is_short_value(sources, call)
            && argument(call, 0).is_some_and(|line| lines.one(line, 0))
    })
}
