//! The functions of a file: which one a name, `this.name` or `handler.bind(this)` stands for, who calls it and what
//! listens with it.
use super::Sources;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression, PropertyKey, TSTypeAnnotation};
use oxc_semantic::NodeId;
use oxc_span::GetSpan;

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
                (&method.key, Member { method: function, ..Member::default() })
            }
            AstKind::PropertyDefinition(property) => {
                let value = property.value.as_ref();
                let method = value.and_then(|value| self.index.functions.get(&value.span()).copied());
                let written = property.type_annotation.as_deref();
                (&property.key, Member { method, value, written })
            }
            AstKind::FormalParameter(parameter) if parameter.accessibility.is_some() || parameter.readonly => {
                let Some(name) = parameter.pattern.get_binding_identifier() else { return };
                let owner = self.class_around(parameter.span);
                let member = Member { written: parameter.type_annotation.as_deref(), ..Member::default() };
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
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else { return None };
        let data = matches!(call.arguments.first(), Some(Argument::StringLiteral(event)) if event.value == "data");
        let method = member.property.name.as_str();
        (data && LISTENERS.contains(&method)).then_some(())?;
        let handler = self.function_of(call.arguments.get(1)?.as_expression()?)?;
        Some((Listener { stream: &member.object, once: method == "once" }, handler))
    }

    /// The member that `this.name` or `this.#name` stands for.
    pub fn class_member(&self, expression: &Expression) -> Option<&Member<'b>> {
        let (this, name) = match expression.get_inner_expression() {
            Expression::StaticMemberExpression(member) => (&member.object, member.property.name.to_string()),
            Expression::PrivateFieldExpression(member) => (&member.object, format!("#{}", member.field.name)),
            _ => return None,
        };
        let Expression::ThisExpression(this) = this else { return None };
        self.index.members.get(&(self.class_around(this.span), name))
    }

    pub fn function_of(&self, expression: &Expression) -> Option<NodeId> {
        match expression.get_inner_expression() {
            found @ (Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)) => {
                self.index.functions.get(&found.span()).copied()
            }
            Expression::Identifier(name) => {
                let symbol = self.nodes.symbol(name)?;
                let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
                match self.kind(declared) {
                    AstKind::Function(_) => Some(declared),
                    _ => self.function_of(self.nodes.declarator(symbol)?.init.as_ref()?),
                }
            }
            Expression::CallExpression(call) => match call.callee.get_inner_expression() {
                Expression::StaticMemberExpression(member) if member.property.name == "bind" => {
                    self.function_of(&member.object)
                }
                _ => None,
            },
            other => self.class_member(other)?.method,
        }
    }

    pub fn function_around(&self, id: NodeId) -> Option<NodeId> {
        self.nodes.semantic.nodes().ancestor_ids(id).find(|above| is_function(self.kind(*above)))
    }
}
