//! What each kind of place does with a value.
use super::{Flow, Use};
use oxc_ast::AstKind;
use oxc_ast::ast::{
    AssignmentOperator, AssignmentTarget, BinaryOperator, Expression, ForStatementLeft, LogicalOperator,
    ObjectPropertyKind, UnaryOperator,
};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

/// Methods of a list, and of a promise, that hand the value or its items on.
const LIST: [&str; 26] = [
    "map",
    "flatMap",
    "filter",
    "forEach",
    "find",
    "findLast",
    "findIndex",
    "some",
    "every",
    "sort",
    "toSorted",
    "slice",
    "reverse",
    "toReversed",
    "concat",
    "at",
    "reduce",
    "includes",
    "indexOf",
    "join",
    "push",
    "splice",
    "length",
    "then",
    "catch",
    "finally",
];

impl<'f, 'b> Flow<'f, 'b> {
    fn text(&self, span: Span) -> &'b str {
        self.file.nodes.text(span)
    }

    /// The node is what an assignment writes to.
    fn is_written(&self, id: NodeId) -> bool {
        let span = self.file.nodes.semantic.nodes().kind(id).span();
        matches!(self.file.nodes.above(id).1, AstKind::AssignmentExpression(assignment)
            if assignment.left.span() == span)
    }

    /// What is assigned to `id` sets the member `leaf` of what it puts there.
    fn writes_anew(&self, id: NodeId, leaf: &str) -> bool {
        let AstKind::AssignmentExpression(assignment) = self.file.nodes.above(id).1 else {
            return false;
        };
        let written = self.file.nodes.within(assignment.right.span());
        written.into_iter().any(|(_, kind)| {
            matches!(kind, AstKind::ObjectProperty(property)
                if !property.shorthand && property.key.is_specific_static_name(leaf))
        })
    }

    /// The condition asks what `value` is at run time, so neither side takes it at its type's word.
    fn is_guarded(&self, test: Span, value: &str) -> bool {
        let test = self.text(test);
        let asks = [format!("typeof {value} "), format!("{value} instanceof ")];
        asks.iter().any(|asked| test.contains(asked.as_str()))
    }

    fn is_called(&self, id: NodeId) -> bool {
        let span = self.file.nodes.semantic.nodes().kind(id).span();
        matches!(self.file.nodes.above(id).1, AstKind::CallExpression(call) if call.callee.span() == span)
    }

    /// `value.name`.
    fn member(&self, id: NodeId, name: &str, path: &[String]) -> Use {
        let Some((first, rest)) = path.split_first() else {
            let list = self.is_called(id) && name == "forEach" || matches!(name, "length" | "join");
            return if list && !self.copied { Use::Silent } else { Use::Needed };
        };
        if name == first {
            if self.is_written(id) {
                let replaced = rest.last().is_none_or(|leaf| self.writes_anew(id, leaf));
                return if replaced { Use::Written } else { Use::Silent };
            }
            if rest.is_empty() && self.kind == super::METHOD {
                return if self.is_called(id) { Use::Needed } else { Use::Silent };
            }
            return self.node(id, rest);
        }
        if LIST.contains(&name) && self.is_called(id) {
            let call = self.file.nodes.above(id).0;
            return self.list(call, name, path);
        }
        Use::Silent
    }

    pub(super) fn place(&self, child: NodeId, id: NodeId, parent: AstKind<'b>, path: &[String]) -> Use {
        let span = self.file.nodes.semantic.nodes().kind(child).span();
        match parent {
            AstKind::StaticMemberExpression(member) => self.member(id, &member.property.name, path),
            AstKind::ComputedMemberExpression(member) if member.object.span() == span => match &member.expression {
                Expression::StringLiteral(key) => self.member(id, key.value.as_str().unwrap_or_default(), path),
                _ if self.is_written(id) => {
                    if path.is_empty() {
                        Use::Silent
                    } else {
                        Use::Written
                    }
                }
                _ => self.node(id, path),
            },
            AstKind::VariableDeclarator(declarator) => self.pattern(&declarator.id, path),
            AstKind::AssignmentExpression(assignment) if assignment.right.span() == span => match &assignment.left {
                AssignmentTarget::AssignmentTargetIdentifier(name)
                    if assignment.operator == AssignmentOperator::Assign =>
                {
                    match self.file.nodes.symbol(name) {
                        Some(symbol) => self.binding(symbol, path),
                        None => self.gone(),
                    }
                }
                _ => self.gone(),
            },
            AstKind::ObjectProperty(property) if property.value.span() == span => {
                let Some(name) = property.key.static_name().and_then(|name| name.into_cow_str()) else {
                    return self.gone();
                };
                let mut longer = vec![name.to_string()];
                longer.extend_from_slice(path);
                self.node(self.file.nodes.above(id).0, &longer)
            }
            AstKind::SpreadElement(_) => self.spread(id, path),
            AstKind::ArrayExpression(_) => self.node(id, path),
            AstKind::ReturnStatement(_) => self.returned(id, path),
            AstKind::ArrowFunctionExpression(arrow) if arrow.get_expression().is_some() => self.result(id, path),
            AstKind::ExpressionStatement(_) => {
                let nodes = self.file.nodes.semantic.nodes();
                let body = nodes.parent_node(id);
                let function = nodes.parent_node(body.id());
                match function.kind() {
                    AstKind::ArrowFunctionExpression(arrow) if arrow.get_expression().is_some() => {
                        self.result(function.id(), path)
                    }
                    _ => match body.kind() {
                        AstKind::ArrowFunctionExpression(arrow) if arrow.get_expression().is_some() => {
                            self.result(body.id(), path)
                        }
                        _ => Use::Silent,
                    },
                }
            }
            AstKind::CallExpression(call) => {
                let at = call.arguments.iter().position(|argument| argument.span() == span);
                match at {
                    Some(at) => self.argument(id, call, at, path),
                    None => Use::Silent,
                }
            }
            AstKind::NewExpression(made) => {
                let at = made.arguments.iter().position(|argument| argument.span() == span);
                match at {
                    Some(at) => self.construct(made, at, path),
                    None => Use::Silent,
                }
            }
            AstKind::BinaryExpression(binary) => {
                let other = if binary.left.span() == span {
                    &binary.right
                } else {
                    &binary.left
                };
                self.operand(binary.operator, self.text(span), other, path)
            }
            AstKind::UnaryExpression(unary) => match unary.operator {
                UnaryOperator::UnaryPlus | UnaryOperator::UnaryNegation if path.is_empty() => Use::Needed,
                _ => Use::Silent,
            },
            AstKind::LogicalExpression(logical) => {
                if logical.operator == LogicalOperator::And && logical.left.span() == span {
                    Use::Silent
                } else {
                    self.node(id, path)
                }
            }
            AstKind::ConditionalExpression(choice) if choice.test.span() != span => {
                if self.is_guarded(choice.test.span(), self.text(span)) {
                    Use::Silent
                } else {
                    self.node(id, path)
                }
            }
            AstKind::ForOfStatement(each) if each.right.span() == span => match &each.left {
                ForStatementLeft::VariableDeclaration(declared) => {
                    let names = declared.declarations.iter();
                    super::all(names.map(|declarator| self.pattern(&declarator.id, path)))
                }
                _ => self.gone(),
            },
            AstKind::JSXExpressionContainer(_) => self.attribute(id, path),
            AstKind::TemplateLiteral(_)
                if matches!(self.file.nodes.above(id).1, AstKind::TaggedTemplateExpression(_)) =>
            {
                self.gone()
            }
            AstKind::ConditionalExpression(_)
            | AstKind::ComputedMemberExpression(_)
            | AstKind::AssignmentExpression(_)
            | AstKind::ObjectProperty(_)
            | AstKind::TemplateLiteral(_)
            | AstKind::IfStatement(_)
            | AstKind::WhileStatement(_)
            | AstKind::DoWhileStatement(_)
            | AstKind::ForStatement(_)
            | AstKind::ForInStatement(_)
            | AstKind::SwitchStatement(_)
            | AstKind::SwitchCase(_) => Use::Silent,
            _ => self.gone(),
        }
    }

    fn operand(&self, operator: BinaryOperator, own: &str, other: &Expression, path: &[String]) -> Use {
        use BinaryOperator as Op;
        if !path.is_empty() || self.kind == super::METHOD {
            return Use::Silent;
        }
        match operator {
            Op::LessThan | Op::GreaterThan | Op::LessEqualThan | Op::GreaterEqualThan => {
                let last = |text: &str| text.rsplit('.').next().unwrap_or_default().to_string();
                let same = matches!(other.get_inner_expression(), Expression::StaticMemberExpression(_))
                    && last(self.text(other.span())) == last(own);
                if same { Use::Silent } else { Use::Needed }
            }
            Op::Addition => match other.get_inner_expression() {
                Expression::StringLiteral(_) | Expression::TemplateLiteral(_) => Use::Silent,
                _ => Use::Needed,
            },
            Op::Subtraction | Op::Multiplication | Op::Division | Op::Remainder => Use::Needed,
            _ => Use::Silent,
        }
    }

    /// `...value` in an object, a list or a call.
    fn spread(&self, id: NodeId, path: &[String]) -> Use {
        let (holder, kind) = self.file.nodes.above(id);
        match kind {
            AstKind::ObjectExpression(object) => {
                let at = self.file.nodes.semantic.nodes().kind(id).span();
                let replaced = object.properties.iter().any(|each| match each {
                    ObjectPropertyKind::ObjectProperty(property) => {
                        property.span.start > at.start
                            && path
                                .first()
                                .is_some_and(|first| property.key.is_specific_static_name(first))
                    }
                    ObjectPropertyKind::SpreadProperty(_) => false,
                });
                if replaced { Use::Silent } else { self.node(holder, path) }
            }
            AstKind::ArrayExpression(_) if path.is_empty() => {
                if self.copied {
                    Use::Needed
                } else {
                    Use::Silent
                }
            }
            AstKind::ArrayExpression(_) => self.node(holder, path),
            _ => self.gone(),
        }
    }
}
