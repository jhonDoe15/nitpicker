//! Expressions, types and patterns.
use super::lower_decl::{Lower, is_annotation, parts};
use super::{Id, Kind, Literal, Mods, Operator, Variable, literal};
use crate::engine::source::children;
use tree_sitter::Node;

const TYPE_KINDS: &[&str] = &[
    "generic_type",
    "array_type",
    "scoped_type_identifier",
    "annotated_type",
    "integral_type",
    "floating_point_type",
    "boolean_type",
    "type_identifier",
];

impl<'t> Lower<'_, 't> {
    pub(super) fn ty(&mut self, node: Node<'t>) -> Id {
        let kind = match node.kind() {
            "type_identifier" | "identifier" => Kind::Identifier(self.text(node)),
            "scoped_identifier" => return self.name(node),
            "integral_type" | "floating_point_type" | "boolean_type" | "void_type" => {
                Kind::Primitive(self.text(node))
            }
            "scoped_type_identifier" => {
                let items: Vec<Node> = parts(node).into_iter().filter(|part| !is_annotation(*part)).collect();
                let [first, .., last] = items[..] else {
                    return self.expression(node);
                };
                Kind::Select(self.ty(first), self.text(last))
            }
            "generic_type" => {
                let mut items = parts(node).into_iter();
                let Some(base) = items.next() else {
                    return self.expression(node);
                };
                let base = self.ty(base);
                let arguments = items.flat_map(parts).filter(|part| !is_annotation(*part));
                Kind::Parameterized(base, arguments.map(|argument| self.ty(argument)).collect())
            }
            "array_type" => {
                let Some(element) = node.child_by_field_name("element") else {
                    return self.expression(node);
                };
                let element = self.ty(element);
                return self.with_dimensions(element, node.child_by_field_name("dimensions"));
            }
            "annotated_type" => match parts(node).into_iter().rfind(|part| !is_annotation(*part)) {
                Some(inner) => Kind::Annotated(self.ty(inner)),
                None => Kind::Empty,
            },
            "wildcard" => {
                let upper = children(node).iter().any(|part| part.kind() == "super");
                let bound = parts(node).into_iter().rfind(|part| !is_annotation(*part) && part.kind() != "super");
                Kind::Wildcard(bound.map(|bound| (upper, self.ty(bound))))
            }
            _ => return self.expression(node),
        };
        self.push(node, kind)
    }

    /// The written type of a variable, absent for `var`.
    pub(super) fn declared_type(&mut self, written: Node<'t>) -> Option<Id> {
        (self.text(written) != "var").then(|| self.ty(written))
    }

    /// A dotted name outside an expression, as an annotation's type is.
    pub(super) fn name(&mut self, node: Node<'t>) -> Id {
        match (node.child_by_field_name("scope"), node.child_by_field_name("name")) {
            (Some(scope), Some(name)) if node.kind() == "scoped_identifier" => {
                let scope = self.name(scope);
                let name = self.text(name);
                self.push(node, Kind::Select(scope, name))
            }
            _ => {
                let text = self.text(node);
                self.push(node, Kind::Identifier(text))
            }
        }
    }

    fn operand(&mut self, node: Node<'t>, field: &str) -> Id {
        match node.child_by_field_name(field) {
            Some(child) => self.expression(child),
            None => self.push(node, Kind::Empty),
        }
    }

    fn arguments(&mut self, node: Node<'t>) -> Vec<Id> {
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
            "array_initializer" => {
                Kind::NewArray(parts(node).into_iter().map(|part| self.expression(part)).collect())
            }
            "array_access" => Kind::ArrayAccess(self.operand(node, "array"), self.operand(node, "index")),
            "binary_expression" => self.binary(node),
            "unary_expression" => self.unary(node),
            "update_expression" => {
                let operand = match parts(node).first() {
                    Some(only) => self.expression(*only),
                    None => self.push(node, Kind::Empty),
                };
                Kind::Unary { step: true, minus: false, operand }
            }
            "assignment_expression" => {
                let left = self.operand(node, "left");
                let right = self.operand(node, "right");
                if node.child_by_field_name("operator").is_some_and(|operator| operator.kind() != "=") {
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

    fn field_access(&mut self, node: Node<'t>) -> Kind {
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

    fn invocation(&mut self, node: Node<'t>) -> Id {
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
        self.push(node, Kind::Invoke { select, arguments, at, line })
    }

    fn constructor_call(&mut self, node: Node<'t>) -> Id {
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
        self.push(node, Kind::Invoke { select, arguments, at, line })
    }

    fn creation(&mut self, node: Node<'t>) -> Kind {
        let enclosing = node.child(0).filter(|first| first.kind() != "new");
        let enclosing = enclosing.map(|enclosing| self.expression(enclosing));
        let ty = match node.child_by_field_name("type") {
            Some(ty) => self.ty(ty),
            None => self.push(node, Kind::Empty),
        };
        let arguments = self.arguments(node);
        let body = parts(node).into_iter().find(|part| part.kind() == "class_body");
        let body = body.map(|body| self.anonymous(body));
        Kind::NewClass { enclosing, ty, arguments, body }
    }

    fn binary(&mut self, node: Node<'t>) -> Kind {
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

    fn unary(&mut self, node: Node<'t>) -> Kind {
        let minus = node.child_by_field_name("operator").is_some_and(|operator| operator.kind() == "-");
        let written = node.child_by_field_name("operand");
        // javac reads `-1` as one literal.
        if minus && let Some(written) = written.filter(|written| written.kind().ends_with("integer_literal")) {
            return Kind::Literal(Literal::Number(literal::integer(&self.text(written), true)));
        }
        let operand = self.operand(node, "operand");
        Kind::Unary { step: false, minus, operand }
    }

    fn instance_of(&mut self, node: Node<'t>) -> Kind {
        let left = self.operand(node, "left");
        if let Some(pattern) = node.child_by_field_name("pattern") {
            return Kind::InstanceOf(left, self.pattern(pattern));
        }
        let ty = match node.child_by_field_name("right") {
            Some(right) => self.ty(right),
            None => self.push(node, Kind::Empty),
        };
        let Some(name) = node.child_by_field_name("name") else {
            return Kind::InstanceOf(left, ty);
        };
        let binding = self.binding(name, ty);
        Kind::InstanceOf(left, binding)
    }

    fn binding(&mut self, name: Node<'t>, ty: Id) -> Id {
        let text = self.text(name);
        let inferred = matches!(self.ast.kind(ty), Kind::Identifier(word) if word == "var");
        let ty = (!inferred).then_some(ty);
        let variable = Variable { name: text, mods: Mods::default(), ty, init: None, varargs: false };
        let variable = self.push(name, Kind::Variable(Box::new(variable)));
        self.push(name, Kind::BindingPattern(variable))
    }

    pub(super) fn pattern(&mut self, node: Node<'t>) -> Id {
        let items = parts(node);
        match node.kind() {
            "type_pattern" | "record_pattern_component" => match items[..] {
                [.., ty, name] => {
                    let ty = self.ty(ty);
                    self.binding(name, ty)
                }
                _ => self.push(node, Kind::Empty),
            },
            "record_pattern" => {
                let Some(ty) = items.first() else {
                    return self.push(node, Kind::Empty);
                };
                let ty = self.ty(*ty);
                let body = items.iter().find(|part| part.kind() == "record_pattern_body");
                let nested = body.copied().map_or_default(parts);
                let nested = nested.into_iter().map(|part| self.pattern(part)).collect();
                self.push(node, Kind::RecordPattern(ty, nested))
            }
            _ => match items.first() {
                Some(inner) => self.pattern(*inner),
                None => self.push(node, Kind::Empty),
            },
        }
    }

    fn lambda(&mut self, node: Node<'t>) -> Kind {
        let mut params = Vec::new();
        if let Some(written) = node.child_by_field_name("parameters") {
            if written.kind() == "formal_parameters" {
                for part in parts(written) {
                    params.push(self.parameter(part));
                }
            } else {
                let names = if written.kind() == "identifier" { vec![written] } else { parts(written) };
                for name in names {
                    let text = self.text(name);
                    let variable =
                        Variable { name: text, mods: Mods::default(), ty: None, init: None, varargs: false };
                    params.push(self.push(name, Kind::Variable(Box::new(variable))));
                }
            }
        }
        let body = self.operand(node, "body");
        Kind::Lambda(params, body)
    }

    fn reference(&mut self, node: Node<'t>) -> Kind {
        let items = children(node);
        let Some(first) = items.first().copied() else {
            return Kind::Empty;
        };
        let qualifier =
            if TYPE_KINDS.contains(&first.kind()) { self.ty(first) } else { self.expression(first) };
        let last = items.last().copied().unwrap_or(first);
        Kind::MemberReference { qualifier, name: self.text(last), constructor: last.kind() == "new" }
    }
}
