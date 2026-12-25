use super::sites::{IMPORTED, Site};
use crate::context::calls::{Catch, Constant, Use};
use oxc_ast::AstKind;
use oxc_ast::ast::{ArrowFunctionBody, BinaryOperator, BindingPattern, CallExpression, Expression};
use oxc_ast::ast::{LogicalOperator, UnaryOperator};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;

struct Walk {
    uses: Vec<Use>,
    catch: Option<Catch>,
    followed: Vec<SymbolId>,
    call: NodeId,
    home: Option<NodeId>,
    apart: bool,
}

/// Whether what runs in `child` runs at another time, or not always, when `above` runs.
fn divides(site: &Site, child: NodeId, above: NodeId) -> bool {
    let span = site.kind(child).span();
    match site.kind(above) {
        AstKind::Function(_)
        | AstKind::ArrowFunctionExpression(_)
        | AstKind::ForStatement(_)
        | AstKind::ForOfStatement(_)
        | AstKind::ForInStatement(_)
        | AstKind::WhileStatement(_)
        | AstKind::DoWhileStatement(_)
        | AstKind::SwitchCase(_)
        | AstKind::TryStatement(_) => true,
        AstKind::IfStatement(it) => it.test.span() != span,
        AstKind::ConditionalExpression(it) => it.test.span() != span,
        AstKind::LogicalExpression(it) => it.left.span() != span,
        _ => false,
    }
}

/// The innermost loop, function, branch or `try` a node runs in.
fn runs_in(site: &Site, node: NodeId) -> Option<NodeId> {
    let mut child = node;
    site.semantic.nodes().ancestor_ids(node).find(|above| {
        let found = divides(site, child, *above);
        child = *above;
        found
    })
}

/// Whether the function may be left between two of its nodes.
fn leaves_between(site: &Site, from: NodeId, to: NodeId) -> bool {
    let between = to.index().saturating_sub(from.index());
    site.semantic
        .nodes()
        .iter()
        .skip(from.index())
        .take(between)
        .any(|node| {
            matches!(
                node.kind(),
                AstKind::ReturnStatement(_)
                    | AstKind::ThrowStatement(_)
                    | AstKind::BreakStatement(_)
                    | AstKind::ContinueStatement(_)
            ) && !site.semantic.nodes().ancestor_ids(to).any(|above| above == node.id())
        })
}

pub fn of(site: &Site, call: NodeId) -> (Vec<Use>, Option<Catch>, bool) {
    let home = runs_in(site, call);
    let mut walk = Walk {
        uses: Vec::new(),
        catch: None,
        followed: Vec::new(),
        call,
        home,
        apart: false,
    };
    walk.value(site, call);
    (walk.uses, walk.catch, walk.apart)
}

fn written(site: &Site, child: NodeId, parent: NodeId) -> bool {
    let span = site.kind(child).span();
    match site.kind(parent) {
        AstKind::AssignmentExpression(assignment) => assignment.left.span() == span,
        AstKind::ForOfStatement(statement) => statement.left.span() == span,
        AstKind::ForInStatement(statement) => statement.left.span() == span,
        AstKind::UnaryExpression(unary) => unary.operator == UnaryOperator::Delete,
        AstKind::UpdateExpression(_)
        | AstKind::ArrayAssignmentTarget(_)
        | AstKind::ObjectAssignmentTarget(_)
        | AstKind::AssignmentTargetRest(_)
        | AstKind::AssignmentTargetWithDefault(_)
        | AstKind::AssignmentTargetPropertyProperty(_) => true,
        _ => false,
    }
}

fn property_name(site: &Site, span: oxc_span::Span) -> String {
    site.file
        .slice(span.start, span.end)
        .trim_matches(['\'', '"', '`'])
        .to_string()
}

fn constants<'a>(site: &Site<'_, 'a>, call: &CallExpression<'a>) -> Vec<Option<Constant>> {
    call.arguments
        .iter()
        .map(|argument| argument.as_expression().and_then(|value| site.constant(value)))
        .collect()
}

fn handler<'a>(site: &Site<'_, 'a>, call: &CallExpression<'a>) -> Catch {
    let caught = Catch {
        only: true,
        other: true,
        ..Catch::default()
    };
    let Some(Expression::ArrowFunctionExpression(arrow)) =
        call.arguments.first().and_then(|argument| argument.as_expression())
    else {
        return caught;
    };
    if let Some(body) = arrow.body.as_expression() {
        let substitute = site.substitute(body);
        return Catch {
            only: true,
            other: substitute.is_none(),
            substitute,
            rethrows: false,
        };
    }
    match &arrow.body {
        ArrowFunctionBody::FunctionBody(body) => site.handler(&body.statements, true),
        _ => caught,
    }
}

impl Walk {
    fn value<'a>(&mut self, site: &Site<'_, 'a>, node: NodeId) {
        let (child, parent) = site.up(node);
        let span = site.kind(child).span();
        match site.kind(parent) {
            AstKind::AwaitExpression(_) => self.value(site, parent),
            AstKind::ExpressionStatement(_) => {}
            AstKind::ReturnStatement(_) | AstKind::ArrowFunctionExpression(_) => self.uses.push(Use::Returned),
            AstKind::UnaryExpression(unary) if unary.operator.is_void() => {}
            AstKind::UnaryExpression(unary) if unary.operator.is_not() => self.check(None),
            AstKind::IfStatement(it) if it.test.span() == span => self.check(None),
            AstKind::WhileStatement(it) if it.test.span() == span => self.check(None),
            AstKind::ConditionalExpression(it) if it.test.span() == span => self.check(None),
            AstKind::ConditionalExpression(_) => self.branch(site, parent),
            AstKind::LogicalExpression(logical) if logical.left.span() == span => match logical.operator {
                LogicalOperator::And => {
                    self.check(None);
                    self.value(site, parent);
                }
                operator => self.uses.push(Use::Default {
                    operator: operator.as_str().to_string(),
                    value: site.substitute(&logical.right),
                }),
            },
            AstKind::LogicalExpression(_) => self.branch(site, parent),
            AstKind::BinaryExpression(binary) => {
                let other = if binary.left.span() == span {
                    &binary.right
                } else {
                    &binary.left
                };
                let equality = matches!(
                    binary.operator,
                    BinaryOperator::Equality
                        | BinaryOperator::Inequality
                        | BinaryOperator::StrictEquality
                        | BinaryOperator::StrictInequality
                );
                match site
                    .constant(other)
                    .filter(|value| equality && !value.starts_with(IMPORTED))
                {
                    Some(value) => self.check(Some(value)),
                    None => self.uses.push(Use::Opaque),
                }
            }
            AstKind::StaticMemberExpression(member) => self.member(site, parent, &member.property.name),
            AstKind::VariableDeclarator(declarator) => {
                let exported = matches!(
                    site.kind(site.semantic.nodes().parent_id(site.semantic.nodes().parent_id(parent))),
                    AstKind::ExportDeclaration(_)
                );
                let disposed = matches!(
                    site.kind(site.semantic.nodes().parent_id(parent)),
                    AstKind::VariableDeclaration(it) if it.kind.is_using()
                );
                match &declarator.id {
                    _ if exported || disposed => self.uses.push(Use::Opaque),
                    BindingPattern::BindingIdentifier(id) => self.binding(site, id.symbol_id.get()),
                    BindingPattern::ObjectPattern(pattern) if pattern.rest.is_none() => {
                        for property in &pattern.properties {
                            self.uses.push(match property.key.static_name() {
                                Some(_) => Use::Field {
                                    name: property_name(site, property.key.span()),
                                },
                                None => Use::Opaque,
                            });
                        }
                    }
                    _ => self.uses.push(Use::Opaque),
                }
            }
            AstKind::CallExpression(call) if call.callee.span() != span => {
                self.passed(site, call.callee.get_inner_expression(), &call.arguments, span);
            }
            AstKind::NewExpression(call) if call.callee.span() != span => {
                self.passed(site, call.callee.get_inner_expression(), &call.arguments, span);
            }
            _ => self.uses.push(Use::Opaque),
        }
    }

    /// The value of a branch: what is done with it is also done with the value of the other branch.
    fn branch(&mut self, site: &Site, node: NodeId) {
        self.apart = true;
        self.value(site, node);
    }

    fn check(&mut self, against: Option<Constant>) {
        self.uses.push(Use::Check { against });
    }

    fn member<'a>(&mut self, site: &Site<'_, 'a>, member: NodeId, name: &str) {
        let (child, parent) = site.up(member);
        match site.kind(parent) {
            AstKind::CallExpression(call) if call.callee.span() == site.kind(child).span() => {
                if name == "catch" {
                    self.catch.get_or_insert_with(|| handler(site, call));
                    self.value(site, parent);
                } else {
                    let constants = constants(site, call);
                    self.uses.push(Use::Method {
                        name: name.to_string(),
                        constants,
                    });
                }
            }
            _ if written(site, child, parent) => self.uses.push(Use::Opaque),
            _ => self.uses.push(Use::Field { name: name.to_string() }),
        }
    }

    fn binding(&mut self, site: &Site, symbol: Option<SymbolId>) {
        let Some(symbol) = symbol else {
            self.uses.push(Use::Opaque);
            return;
        };
        if self.followed.contains(&symbol) {
            return;
        }
        self.followed.push(symbol);
        for reference in site.semantic.symbol_references(symbol) {
            if reference.is_write() || !reference.is_value() {
                self.uses.push(Use::Opaque);
            } else {
                self.apart |= runs_in(site, reference.node_id()) != self.home
                    || leaves_between(site, self.call, reference.node_id());
                self.value(site, reference.node_id());
            }
        }
    }

    fn passed<'a>(
        &mut self,
        site: &Site<'_, 'a>,
        callee: &Expression<'a>,
        arguments: &[oxc_ast::ast::Argument<'a>],
        span: oxc_span::Span,
    ) {
        let Some(position) = arguments
            .iter()
            .position(|argument| argument.span().contains_inclusive(span))
        else {
            self.uses.push(Use::Opaque);
            return;
        };
        if arguments[..=position]
            .iter()
            .any(|argument| argument.as_expression().is_none())
        {
            self.uses.push(Use::Opaque);
            return;
        }
        let others = arguments
            .iter()
            .enumerate()
            .filter(|(at, _)| *at != position)
            .map(|(_, argument)| argument.as_expression().and_then(|value| site.constant(value)))
            .collect();
        let span = callee.span();
        let mut into = site.file.slice(span.start, span.end).to_string();
        let mut file = None;
        if let Some(symbol) = site.symbol(callee) {
            let declaration = site.semantic.scoping().symbol_declaration(symbol);
            let import = site.semantic.nodes().parent_id(declaration);
            match (site.kind(declaration), site.kind(import)) {
                (AstKind::ImportSpecifier(named), AstKind::ImportDeclaration(import)) => {
                    into = named.imported.name().to_string();
                    file = import.source.value.as_str().map(|source| format!("{IMPORTED}{source}"));
                }
                (AstKind::ImportDefaultSpecifier(_), AstKind::ImportDeclaration(import)) => {
                    into = "default".to_string();
                    file = import.source.value.as_str().map(|source| format!("{IMPORTED}{source}"));
                }
                (AstKind::Function(_), _) => file = Some(site.relative.to_string()),
                (AstKind::VariableDeclarator(declarator), _)
                    if matches!(
                        declarator.init.as_ref().map(Expression::get_inner_expression),
                        Some(Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_))
                    ) =>
                {
                    file = Some(site.relative.to_string());
                }
                _ => {}
            }
        }
        self.uses.push(Use::Passed {
            into,
            file,
            position,
            others,
        });
    }
}
