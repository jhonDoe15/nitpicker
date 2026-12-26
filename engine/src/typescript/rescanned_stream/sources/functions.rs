//! The functions of a file: which one a name, `this.name` or `handler.bind(this)` stands for, who calls it and what
//! listens with it.
use super::{Place, Sources};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression, PropertyKey, Statement, TSTypeAnnotation};
use oxc_semantic::NodeId;
use oxc_span::GetSpan;

const MAX_NAMES: usize = 8;
const LISTENERS: [&str; 4] = ["on", "once", "addListener", "prependListener"];

/// `stream.on('data', handler)`.
#[derive(Clone, Copy)]
pub struct Listener<'b> {
    pub stream: &'b Expression<'b>,
    pub once: bool,
}

/// What a class says about one of its members.
#[derive(Default)]
pub struct Member<'b> {
    pub method: Option<NodeId>,
    pub value: Option<&'b Expression<'b>>,
    pub written: Option<&'b TSTypeAnnotation<'b>>,
}

fn is_function(kind: AstKind) -> bool {
    matches!(kind, AstKind::Function(_) | AstKind::ArrowFunctionExpression(_))
}

fn only_return<'b>(statements: &'b [Statement<'b>]) -> Option<&'b Expression<'b>> {
    match statements {
        [Statement::ReturnStatement(leave)] => leave.argument.as_ref(),
        _ => None,
    }
}

impl<'b> Sources<'b> {
    /// Lists the members of every class, then who calls and who listens with each function.
    pub(super) fn link(&mut self) {
        for node in self.nodes.semantic.nodes().iter() {
            match node.kind() {
                AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => {
                    self.index.functions.insert(node.kind().span(), node.id());
                }
                _ => {}
            }
        }
        for node in self.nodes.semantic.nodes().iter() {
            self.add_member(node.id(), node.kind());
        }
        for call in self.index.calls.clone() {
            if let Some((listener, handler)) = self.listened(call) {
                self.index.listeners.entry(handler).or_default().push(listener);
            } else if let Some(function) = self.function_of(&call.callee) {
                self.index.calls_to.entry(function).or_default().push(call);
            }
        }
    }

    fn add_member(&mut self, id: NodeId, kind: AstKind<'b>) {
        let (key, member): (&PropertyKey, Member<'b>) = match kind {
            AstKind::MethodDefinition(method) => {
                let function = self.index.functions.get(&method.value.span).copied();
                (
                    &method.key,
                    Member {
                        method: function,
                        ..Member::default()
                    },
                )
            }
            AstKind::PropertyDefinition(property) => {
                let value = property.value.as_ref();
                let method = value.and_then(|value| self.index.functions.get(&value.span()).copied());
                let written = property.type_annotation.as_deref();
                (&property.key, Member { method, value, written })
            }
            AstKind::FormalParameter(parameter) if parameter.accessibility.is_some() || parameter.readonly => {
                let Some(name) = parameter.pattern.get_binding_identifier() else {
                    return;
                };
                let owner = self.class_around(parameter.span);
                let member = Member {
                    written: parameter.type_annotation.as_deref(),
                    ..Member::default()
                };
                self.index.members.insert((owner, name.name.to_string()), member);
                return;
            }
            _ => return,
        };
        let owner = self.class_around(self.nodes.semantic.nodes().kind(id).span());
        let name = self.nodes.text(key.span()).to_string();
        self.index.members.insert((owner, name), member);
    }

    fn listened(&self, call: &'b CallExpression<'b>) -> Option<(Listener<'b>, NodeId)> {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return None;
        };
        let data = matches!(call.arguments.first(), Some(Argument::StringLiteral(event)) if event.value == "data");
        let method = member.property.name.as_str();
        (data && LISTENERS.contains(&method)).then_some(())?;
        let handler = self.function_of(call.arguments.get(1)?.as_expression()?)?;
        Some((
            Listener {
                stream: &member.object,
                once: method == "once",
            },
            handler,
        ))
    }

    /// The member that `this.name` or `this.#name` stands for.
    pub fn class_member(&self, expression: &Expression) -> Option<&Member<'b>> {
        let (this, name) = match expression.get_inner_expression() {
            Expression::StaticMemberExpression(member) => (&member.object, member.property.name.to_string()),
            Expression::PrivateFieldExpression(member) => (&member.object, format!("#{}", member.field.name)),
            _ => return None,
        };
        let Expression::ThisExpression(this) = this else {
            return None;
        };
        self.index.members.get(&(self.class_around(this.span), name))
    }

    pub fn function_of(&self, expression: &Expression) -> Option<NodeId> {
        self.function_within(expression, 0)
    }

    /// Names are followed only so far: `var run = run.bind(null)` is made of itself.
    fn function_within(&self, expression: &Expression, depth: usize) -> Option<NodeId> {
        if depth > MAX_NAMES {
            return None;
        }
        match expression.get_inner_expression() {
            found @ (Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)) => {
                self.index.functions.get(&found.span()).copied()
            }
            Expression::Identifier(name) => {
                let symbol = self.nodes.symbol(name)?;
                let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
                match self.kind(declared) {
                    AstKind::Function(_) => Some(declared),
                    _ => self.function_within(self.nodes.declarator(symbol)?.init.as_ref()?, depth + 1),
                }
            }
            Expression::CallExpression(call) => match call.callee.get_inner_expression() {
                Expression::StaticMemberExpression(member) if member.property.name == "bind" => {
                    self.function_within(&member.object, depth + 1)
                }
                _ => None,
            },
            other => self.class_member(other)?.method,
        }
    }

    pub fn parameter_place(&self, function: NodeId, at: usize) -> Option<Place> {
        let parameters = match self.kind(function) {
            AstKind::Function(function) => &function.params,
            AstKind::ArrowFunctionExpression(arrow) => &arrow.params,
            _ => return None,
        };
        Some(Place::of(
            parameters.items.get(at)?.pattern.get_binding_identifier()?.symbol_id(),
        ))
    }

    /// What a function of the file answers, when it is one expression or one `return`.
    pub fn answer(&self, callee: &Expression) -> Option<&'b Expression<'b>> {
        match self.kind(self.function_of(callee)?) {
            AstKind::ArrowFunctionExpression(arrow) if arrow.get_expression().is_some() => arrow.get_expression(),
            AstKind::ArrowFunctionExpression(arrow) => only_return(&arrow.body.as_function_body()?.statements),
            AstKind::Function(function) => only_return(&function.body.as_deref()?.statements),
            _ => None,
        }
    }

    pub fn function_around(&self, id: NodeId) -> Option<NodeId> {
        self.nodes
            .semantic
            .nodes()
            .ancestor_ids(id)
            .find(|above| is_function(self.kind(*above)))
    }
}
