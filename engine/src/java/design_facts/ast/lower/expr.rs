//! Expressions.
use super::super::{Id, Kind, Literal, Mods, Operator, Variable, literal};
use super::types::TYPE_KINDS;
use super::{Lower, parts};
use crate::engine::source::children;
use tree_sitter::Node;

impl<'t> Lower<'_, 't> {
    pub(super) fn operand(&mut self, node: Node<'t>, field: &str) -> Id {
        match node.child_by_field_name(field) {
            Some(child) => self.expression(child),
            None => self.push(node, Kind::Empty),
        }
    }

    pub(super) fn arguments(&mut self, node: Node<'t>) -> Vec<Id> {
        let listed = node.child_by_field_name("arguments").map_or_default(parts);
        listed.into_iter().map(|argument| self.expression(argument)).collect()
    }

    pub(super) fn expression(&mut self, node: Node<'t>) -> Id {
        let kind = match node.kind() {
            "identifier" | "this" | "super" => Kind::Identifier(self.text(node)),
            "decimal_integer_literal" | "hex_integer_literal" | "octal_integer_literal" | "binary_integer_literal" => {
                Kind::Literal(Literal::Number(literal::integer(&self.text(node), false)))
            }
            "decimal_floating_point_literal" | "hex_floating_point_literal" => {
                Kind::Literal(Literal::Number(literal::floating(&self.text(node))))
            }
            "character_literal" => Kind::Literal(Literal::Character(literal::quoted(&self.text(node)))),
            "string_literal" => Kind::Literal(Literal::Text(literal::quoted(&self.text(node)))),
            "true" | "false" => Kind::Literal(Literal::Boolean),
            "null_literal" => Kind::Literal(Literal::Null),
            "parenthesized_expression" => match parts(node).first() {
                Some(inner) => Kind::Parens(self.expression(*inner)),
                None => Kind::Empty,
            },
            "class_literal" => match parts(node).first() {
                Some(ty) => Kind::Select(self.ty(*ty), "class".to_string()),
                None => Kind::Empty,
            },
            "field_access" => self.field_access(node),
            "method_invocation" => return self.invocation(node),
            "explicit_constructor_invocation" => return self.constructor_call(node),
            "object_creation_expression" => self.creation(node),
            "array_creation_expression" => {
                let mut all = Vec::new();
                if let Some(ty) = node.child_by_field_name("type") {
                    all.push(self.ty(ty));
                }
                for part in parts(node) {
                    if part.kind() == "dimensions_expr" {
                        all.extend(parts(part).into_iter().map(|size| self.expression(size)));
                    } else if part.kind() == "array_initializer" {
                        all.push(self.expression(part));
                    }
                }
                Kind::NewArray(all)
            }
            "array_initializer" => Kind::NewArray(parts(node).into_iter().map(|part| self.expression(part)).collect()),
            "array_access" => Kind::ArrayAccess(self.operand(node, "array"), self.operand(node, "index")),
            "binary_expression" => self.binary(node),
            "unary_expression" => self.unary(node),
            "update_expression" => {
                let operand = match parts(node).first() {
                    Some(only) => self.expression(*only),
                    None => self.push(node, Kind::Empty),
                };
                Kind::Unary {
                    step: true,
                    minus: false,
                    operand,
                }
            }
            "assignment_expression" => {
                let left = self.operand(node, "left");
                let right = self.operand(node, "right");
                if node
                    .child_by_field_name("operator")
                    .is_some_and(|operator| operator.kind() != "=")
                {
                    Kind::Compound(left, right)
                } else {
                    Kind::Assign(left, right)
                }
            }
            "ternary_expression" => Kind::Conditional(
                self.operand(node, "condition"),
                self.operand(node, "consequence"),
                self.operand(node, "alternative"),
            ),
            "instanceof_expression" => self.instance_of(node),
            "cast_expression" => {
                let mut cursor = node.walk();
                let written: Vec<Node> = node.children_by_field_name("type", &mut cursor).collect();
                let types: Vec<Id> = written.into_iter().map(|one| self.ty(one)).collect();
                let ty = match types[..] {
                    [one] => one,
                    _ => self.push(node, Kind::Other(types)),
                };
                Kind::Cast(ty, self.operand(node, "value"))
            }
            "lambda_expression" => self.lambda(node),
            "method_reference" => self.reference(node),
            "switch_expression" => return self.switch(node),
            "block" => return self.block(node),
            _ => Kind::Other(parts(node).into_iter().map(|part| self.expression(part)).collect()),
        };
        self.push(node, kind)
    }

    pub(super) fn field_access(&mut self, node: Node<'t>) -> Kind {
        let object = node.child_by_field_name("object");
        let mut base = self.operand(node, "object");
        let qualified_super = children(node)
            .into_iter()
            .find(|part| part.kind() == "super" && Some(part.id()) != object.map(|object| object.id()));
        if let Some(word) = qualified_super {
            base = self.push(word, Kind::Select(base, "super".to_string()));
        }
        Kind::Select(base, self.field(node, "field"))
    }

    pub(super) fn invocation(&mut self, node: Node<'t>) -> Id {
        let name = node.child_by_field_name("name").unwrap_or(node);
        let text = self.text(name);
        let select = if node.child_by_field_name("object").is_some() {
            let object = node.child_by_field_name("object");
            let mut base = self.operand(node, "object");
            let qualified_super = children(node)
                .into_iter()
                .find(|part| part.kind() == "super" && Some(part.id()) != object.map(|object| object.id()));
            if let Some(word) = qualified_super {
                base = self.push(word, Kind::Select(base, "super".to_string()));
            }
            let select = self.push(node, Kind::Select(base, text));
            self.ast.nodes[select as usize].end = name.end_byte();
            select
        } else {
            self.push(name, Kind::Identifier(text))
        };
        let arguments = self.arguments(node);
        let (at, line) = (name.start_byte(), name.start_position().row + 1);
        self.push(
            node,
            Kind::Invoke {
                select,
                arguments,
                at,
                line,
            },
        )
    }

    pub(super) fn constructor_call(&mut self, node: Node<'t>) -> Id {
        let word = node.child_by_field_name("constructor").unwrap_or(node);
        let text = self.text(word);
        let select = if node.child_by_field_name("object").is_some() {
            let base = self.operand(node, "object");
            let select = self.push(node, Kind::Select(base, text));
            self.ast.nodes[select as usize].end = word.end_byte();
            select
        } else {
            self.push(word, Kind::Identifier(text))
        };
        let arguments = self.arguments(node);
        let (at, line) = (word.start_byte(), word.start_position().row + 1);
        self.push(
            node,
            Kind::Invoke {
                select,
                arguments,
                at,
                line,
            },
        )
    }

    pub(super) fn creation(&mut self, node: Node<'t>) -> Kind {
        let enclosing = node.child(0).filter(|first| first.kind() != "new");
        let enclosing = enclosing.map(|enclosing| self.expression(enclosing));
        let ty = match node.child_by_field_name("type") {
            Some(ty) => self.ty(ty),
            None => self.push(node, Kind::Empty),
        };
        let arguments = self.arguments(node);
        let body = parts(node).into_iter().find(|part| part.kind() == "class_body");
        let body = body.map(|body| self.anonymous(body));
        Kind::NewClass {
            enclosing,
            ty,
            arguments,
            body,
        }
    }

    pub(super) fn binary(&mut self, node: Node<'t>) -> Kind {
        let (left, right) = (self.operand(node, "left"), self.operand(node, "right"));
        let operator = match node.child_by_field_name("operator").map(|operator| operator.kind()) {
            Some("||") => Operator::Or,
            Some("&&") => Operator::And,
            Some("==") => Operator::Equal,
            Some("!=") => Operator::NotEqual,
            Some("+") => {
                if let (Kind::Literal(Literal::Text(a)), Kind::Literal(Literal::Text(b))) =
                    (self.ast.kind(left), self.ast.kind(right))
                {
                    return Kind::Literal(Literal::Text(format!("{a}{b}")));
                }
                Operator::Other
            }
            _ => Operator::Other,
        };
        Kind::Binary(operator, left, right)
    }

    pub(super) fn unary(&mut self, node: Node<'t>) -> Kind {
        let minus = node
            .child_by_field_name("operator")
            .is_some_and(|operator| operator.kind() == "-");
        let written = node.child_by_field_name("operand");
        // javac reads `-1` as one literal.
        if minus && let Some(written) = written.filter(|written| written.kind().ends_with("integer_literal")) {
            return Kind::Literal(Literal::Number(literal::integer(&self.text(written), true)));
        }
        let operand = self.operand(node, "operand");
        Kind::Unary {
            step: false,
            minus,
            operand,
        }
    }

    pub(super) fn lambda(&mut self, node: Node<'t>) -> Kind {
        let mut params = Vec::new();
        if let Some(written) = node.child_by_field_name("parameters") {
            if written.kind() == "formal_parameters" {
                for part in parts(written) {
                    params.push(self.parameter(part));
                }
            } else {
                let names = if written.kind() == "identifier" {
                    vec![written]
                } else {
                    parts(written)
                };
                for name in names {
                    let text = self.text(name);
                    let variable = Variable {
                        name: text,
                        mods: Mods::default(),
                        ty: None,
                        init: None,
                        varargs: false,
                    };
                    params.push(self.push(name, Kind::Variable(Box::new(variable))));
                }
            }
        }
        let body = self.operand(node, "body");
        Kind::Lambda(params, body)
    }

    pub(super) fn reference(&mut self, node: Node<'t>) -> Kind {
        let items = children(node);
        let Some(first) = items.first().copied() else {
            return Kind::Empty;
        };
        let qualifier = if TYPE_KINDS.contains(&first.kind()) {
            self.ty(first)
        } else {
            self.expression(first)
        };
        let last = items.last().copied().unwrap_or(first);
        Kind::MemberReference {
            qualifier,
            name: self.text(last),
            constructor: last.kind() == "new",
        }
    }
}
