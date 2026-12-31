//! Expressions in the order javac evaluates them, each giving its value.
use super::values::{Frame, Origin, Value, Walk};
use crate::engine::source::named_children;
use crate::java::types::expr::{Binding, Receiver};
use crate::java::types::model::Type;
use tree_sitter::Node;

const STATEMENTS: &[&str] = &[
    "block",
    "switch_block",
    "local_variable_declaration",
    "expression_statement",
    "return_statement",
    "throw_statement",
];

impl<'a> Walk<'_, 'a> {
    pub fn kind_of(&self, node: Node) -> Option<Type> {
        self.context.resolver.type_of(node)
    }

    pub fn eval(&mut self, node: Node<'a>) -> Value {
        let context = self.context;
        if matches!(node.kind(), "identifier" | "field_access" | "binary_expression")
            && context.resolver.constant_string(node).is_some()
        {
            return (
                self.kinded(Origin::Literal, Some(super::kinds::Kind::Literal)),
                Some(Type::class(super::values::STRING)),
            );
        }
        match node.kind() {
            "parenthesized_expression" => match named_children(node)
                .into_iter()
                .find(|part| !part.kind().ends_with("comment"))
            {
                Some(inner) => self.eval(inner),
                None => self.plain(None),
            },
            "cast_expression" => {
                let Some(inner) = node.child_by_field_name("value") else {
                    return self.plain(None);
                };
                let value = self.eval(inner);
                let target = node.child_by_field_name("type").and_then(|_| self.kind_of(node));
                if matches!(value.1, Some(Type::Primitive(_))) || matches!(target, Some(Type::Primitive(_))) {
                    return self.boxed(value, target.as_ref());
                }
                let upcast = match (&value.1, &target) {
                    (Some(Type::Class(from, _)), Some(Type::Class(to, _))) => {
                        from == to || context.resolver.index.is_subtype(from, to)
                    }
                    (Some(Type::Array(_)), Some(Type::Class(to, _))) => {
                        super::pairs::ARRAY_SUPERS.contains(&to.as_str())
                    }
                    _ => false,
                };
                if upcast { value } else { (value.0, target) }
            }
            "null_literal" => (self.fresh(Origin::Null), Some(Type::Null)),
            "string_literal" => (
                self.kinded(Origin::Literal, Some(super::kinds::Kind::Literal)),
                self.kind_of(node),
            ),
            "this" => (0, self.kind_of(node)),
            "identifier" => self.name(node),
            "field_access" => self.field_access(node),
            "method_invocation" => self.call(node),
            "assignment_expression" => self.assign(node),
            "update_expression" => {
                let target = named_children(node).into_iter().next();
                if let Some(target) = target.filter(|target| target.kind() == "identifier") {
                    let value = self.plain(self.kind_of(target));
                    self.set_local(context.text(target), value);
                }
                self.plain(self.kind_of(node))
            }
            "ternary_expression" => self.ternary(node),
            "binary_expression" => self.binary(node),
            "instanceof_expression" => {
                let value = node.child_by_field_name("left").map(|left| self.eval(left));
                let named = node.child_by_field_name("name").or_else(|| {
                    named_children(node)
                        .into_iter()
                        .find(|part| part.kind() == "type_pattern")
                        .and_then(|pattern| {
                            named_children(pattern)
                                .into_iter()
                                .find(|part| part.kind() == "identifier")
                        })
                });
                if let (Some(name), Some(value)) = (named, value) {
                    let kind = node
                        .child_by_field_name("right")
                        .and_then(|kind| context.resolver.type_node(kind));
                    self.declare(context.text(name), (value.0, kind.clone()), kind);
                }
                self.plain(Some(Type::Primitive("boolean")))
            }
            "lambda_expression" => {
                self.lambda(node);
                self.plain(None)
            }
            "object_creation_expression" => {
                for part in named_children(node) {
                    match part.kind() {
                        "argument_list" => self.arguments(part),
                        "class_body" => self.class_body(part),
                        _ => {}
                    }
                }
                let created = self
                    .context
                    .resolver
                    .resolve_constructor(node)
                    .and_then(|found| super::created(self.context, &found));
                match created {
                    Some(label) => (self.fresh(Origin::Call(label)), self.kind_of(node)),
                    None => self.plain(self.kind_of(node)),
                }
            }
            "switch_expression" => {
                self.switch(node);
                self.plain(self.kind_of(node))
            }
            kind if STATEMENTS.contains(&kind) => {
                self.statement(node);
                self.plain(None)
            }
            "class_body" => {
                self.class_body(node);
                self.plain(None)
            }
            "array_access" => {
                let mut parts = named_children(node).into_iter().map(|part| self.eval(part));
                let held = parts.next().and_then(|array| array.1);
                parts.for_each(drop);
                match held {
                    Some(Type::Array(element)) if element.is_class_or_array() => self.plain(Some(*element)),
                    _ => self.plain(self.kind_of(node)),
                }
            }
            _ => {
                for part in named_children(node) {
                    self.eval(part);
                }
                self.plain(self.kind_of(node))
            }
        }
    }

    pub fn arguments(&mut self, list: Node<'a>) {
        for argument in named_children(list) {
            self.eval(argument);
        }
    }

    fn name(&mut self, node: Node<'a>) -> Value {
        let context = self.context;
        let name = context.text(node);
        match context.resolver.binding(node, name) {
            Some(Binding::Local(declared)) => {
                if let Some(local) = self.env.locals.iter().rev().find(|local| &*local.name == name) {
                    return (local.value, local.kind.as_deref().cloned());
                }
                if let Some(value) = self.component(node, name, declared.as_ref()) {
                    return value;
                }
                self.captured(name, declared, node)
            }
            Some(Binding::Field(_, declaring, field)) => {
                let declaring = declaring.name.clone();
                let kind = Some(stored_kind(
                    super::super::observed::observed(context, node),
                    &field.kind,
                ));
                self.field(Some(0), &declaring, field, kind)
            }
            None => match self.env.locals.iter().rev().find(|local| &*local.name == name) {
                Some(local) => (local.value, local.kind.as_deref().cloned()),
                None => self.plain(self.kind_of(node)),
            },
        }
    }

    /// A record component named in a method of its record other than the compact constructor: its field.
    fn component(&mut self, node: Node<'a>, name: &str, kind: Option<&Type>) -> Option<Value> {
        if matches!(self.frame, Frame::Lambda(_)) {
            return None;
        }
        let record = crate::engine::source::ancestor(
            node,
            &[
                "record_declaration",
                "class_body",
                "lambda_expression",
                "compact_constructor_declaration",
            ],
        )?;
        if record.kind() == "class_body" && parent_is_record(record) {
            let holder = crate::engine::source::parent(record)?;
            let declaring = self.context.resolver.scope.names.get(&holder.id())?.clone();
            let listed = holder.child_by_field_name("parameters").is_some_and(|parameters| {
                named_children(parameters).iter().any(|component| {
                    component
                        .child_by_field_name("name")
                        .is_some_and(|named| self.context.text(named) == name)
                })
            });
            let (_, field) = self.context.resolver.index.field(&declaring, name).filter(|_| listed)?;
            return Some(self.field(Some(0), &declaring, field, kind.cloned()));
        }
        None
    }

    fn field_access(&mut self, node: Node<'a>) -> Value {
        let context = self.context;
        let Some(object) = node.child_by_field_name("object") else {
            return self.plain(None);
        };
        let named = node.child_by_field_name("field");
        if named.is_none_or(|field| field.kind() == "this") {
            return (0, self.kind_of(node));
        }
        let holder = match object.kind() {
            "this" | "super" => Some(0),
            _ => match context.resolver.receiver(object) {
                Some(Receiver::Static(_)) => None,
                _ => Some(self.eval(object).0),
            },
        };
        let Some((declaring, name)) = super::super::fields::field_key(context, node) else {
            return self.plain(self.kind_of(node));
        };
        let Some((_, field)) = context.resolver.index.field(&declaring, &name) else {
            return self.plain(self.kind_of(node));
        };
        let kind = Some(stored_kind(
            super::super::observed::observed(context, node),
            &field.kind,
        ));
        self.field(holder, &declaring, field, kind)
    }

    fn assign(&mut self, node: Node<'a>) -> Value {
        let context = self.context;
        let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right")) else {
            return self.plain(None);
        };
        let plain = node
            .child_by_field_name("operator")
            .is_some_and(|operator| context.text(operator) == "=");
        if left.kind() == "field_access" {
            if let Some(object) = left
                .child_by_field_name("object")
                .filter(|object| !matches!(object.kind(), "this" | "super"))
                && !matches!(context.resolver.receiver(object), Some(Receiver::Static(_)))
            {
                self.eval(object);
            }
        } else if left.kind() == "array_access" {
            for part in named_children(left) {
                self.eval(part);
            }
        }
        let value = self.eval(right);
        let target = self.kind_of(left);
        let known = self.known(right, &value, target.as_ref());
        let value = if plain {
            self.boxed(value, target.as_ref())
        } else {
            self.plain(target)
        };
        match left.kind() {
            "identifier" => match context.resolver.binding(left, context.text(left)) {
                Some(Binding::Local(_)) => {
                    self.set_local(context.text(left), value.clone());
                    self.holds(context.text(left), known);
                }
                Some(Binding::Field(_, declaring, field)) => self.forget(&declaring.name, &field.name),
                None => {}
            },
            "field_access" => {
                if let Some((declaring, name)) = super::super::fields::field_key(context, left) {
                    self.forget(&declaring, &name);
                }
            }
            _ => {}
        }
        value
    }

    pub fn forget(&mut self, declaring: &str, name: &str) {
        let binary = super::super::names::binary(self.context, declaring);
        self.env.loads.retain(|load| load.1 != binary || load.2 != name);
    }

    fn ternary(&mut self, node: Node<'a>) -> Value {
        let condition = node.child_by_field_name("condition");
        let (Some(consequence), Some(alternative)) = (
            node.child_by_field_name("consequence"),
            node.child_by_field_name("alternative"),
        ) else {
            return self.plain(None);
        };
        if let Some(test) = super::super::folds::fixed(self.context, condition) {
            return self.eval(if test { consequence } else { alternative });
        }
        if let Some(condition) = condition {
            self.eval(condition);
        }
        let before = self.env.clone();
        let first = self.eval(consequence);
        let after = std::mem::replace(&mut self.env, before);
        let second = self.eval(alternative);
        self.merge(after);
        let literal = |walk: &Self, value: &Value| {
            if walk.origins[value.0 as usize] == Origin::Literal {
                Some(Type::class("java.lang.Object"))
            } else {
                value.1.clone()
            }
        };
        if let Some(numeric) = super::pairs::numeric_conditional(first.1.as_ref(), second.1.as_ref()) {
            return self.plain(Some(numeric));
        }
        let kind = match (&first.1, &second.1) {
            (Some(Type::Class(one, _)), Some(Type::Class(two, _)))
                if (one == super::values::STRING) != (two == super::values::STRING) =>
            {
                super::pairs::common_superclass(self.context, one, two).map(|name| Type::class(&name))
            }
            _ => super::merged(
                self.context,
                literal(self, &first).as_ref(),
                literal(self, &second).as_ref(),
            ),
        };
        if first.0 == second.0 {
            return (first.0, kind);
        }
        let met = self.met(first.0, second.0);
        let mixed = self.mixes(&first, &second);
        let value = self.met_field(&first, &second);
        if mixed {
            self.mixed.insert(value);
        }
        if let Some(met) = met {
            self.kinds.insert(value, met);
        }
        (value, kind)
    }

    fn binary(&mut self, node: Node<'a>) -> Value {
        let operator = node
            .child_by_field_name("operator")
            .map_or_default(|operator| operator.kind());
        let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right")) else {
            return self.plain(None);
        };
        let first = self.eval(left);
        if matches!(operator, "&&" | "||") {
            let before = self.env.clone();
            self.eval(right);
            self.merge(before);
            return self.plain(Some(Type::Primitive("boolean")));
        }
        let second = self.eval(right);
        if matches!(operator, "==" | "!=") {
            self.compared(node, &first, &second);
        }
        self.plain(self.kind_of(node))
    }
}

/// The type a field read gives: that of the values stored in the field, boxed when the field is of a boxed type.
fn stored_kind(observed: Option<Type>, declared: &Type) -> Type {
    match (observed, declared) {
        (Some(Type::Primitive(name)), Type::Class(object, _)) if object == "java.lang.Object" => {
            super::values::box_of(name).map_or_else(|| declared.clone(), Type::class)
        }
        (Some(Type::Primitive(_)) | None, _) => declared.clone(),
        (Some(kind), _) => kind,
    }
}

fn parent_is_record(body: Node) -> bool {
    crate::engine::source::parent(body).is_some_and(|holder| holder.kind() == "record_declaration")
}
