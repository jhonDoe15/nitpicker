//! The type of an expression from its kind and its parts.
use super::{Receiver, STRING, numeric_rank};
use crate::java::fields::Fields;
use crate::java::types::model::Type;
use crate::java::types::scope::{Resolver, enclosing_type};
use tree_sitter::Node;

mod conditional;
mod switches;

/// The type of an operation on a number of that rank.
fn promoted(rank: u8) -> Type {
    Type::Primitive(match rank {
        0 => "int",
        1 => "long",
        2 => "float",
        _ => "double",
    })
}

fn literal_type(kind: &str, text: &str) -> Option<Type> {
    let suffixed = |letters: [char; 2]| text.ends_with(letters);
    Some(match kind {
        "string_literal" => Type::class(STRING),
        "character_literal" => Type::Primitive("char"),
        "true" | "false" | "instanceof_expression" => Type::Primitive("boolean"),
        "null_literal" => Type::Null,
        "decimal_integer_literal" | "hex_integer_literal" | "octal_integer_literal" | "binary_integer_literal" => {
            promoted(u8::from(suffixed(['l', 'L'])))
        }
        "decimal_floating_point_literal" | "hex_floating_point_literal" if suffixed(['f', 'F']) => {
            Type::Primitive("float")
        }
        "decimal_floating_point_literal" | "hex_floating_point_literal" => Type::Primitive("double"),
        _ => return None,
    })
}

/// The class named before `.this`.
fn outer_this(text: &str) -> Option<String> {
    let before = text.trim_end().strip_suffix("this")?;
    let named = before.trim_end().strip_suffix('.')?;
    Some(named.split_whitespace().collect())
}

impl Resolver<'_> {
    pub(super) fn compute_type(&self, expression: Node) -> Option<Type> {
        let text = self.file.text_of(expression);
        match expression.kind() {
            "class_literal" => {
                let named = expression
                    .named_child(0)
                    .and_then(|kind| self.type_node(kind))
                    .map(Type::boxed);
                Some(Type::Class("java.lang.Class".to_string(), named.into_iter().collect()))
            }
            "this" => enclosing_type(self.file, self.scope, expression).map(|own| self.own_type(&own)),
            "super" => self.type_of_super(&enclosing_type(self.file, self.scope, expression)?),
            "identifier" => self
                .case_constant(expression, text)
                .or_else(|| self.variable(expression, text))
                .or_else(|| self.pattern_variable(expression, text)),
            "field_access" => self.accessed_type(expression, text),
            "method_invocation" => self.call_type(expression),
            "lambda_expression" | "method_reference" => self.lambda_target(expression).filter(|kind| !kind.open()),
            "object_creation_expression" => self.created_type(expression),
            "array_creation_expression" => {
                let element = self.type_node(expression.field("type")?)?;
                let head = text.split('{').next().unwrap_or(text);
                let dimensions = head.matches('[');
                Some(dimensions.fold(element, |kind, _| Type::Array(Box::new(kind))))
            }
            "cast_expression" => self.type_node(expression.field("type")?),
            "array_access" => match self.operand(expression, "array")? {
                Type::Array(element) => Some(*element),
                _ => None,
            },
            "assignment_expression" => self.operand(expression, "left"),
            "update_expression" => expression.named_child(0).and_then(|node| self.type_of(node)),
            "unary_expression" => {
                let inner = self.operand(expression, "operand")?;
                if self.file.text_of(expression.field("operator")?) == "!" {
                    return Some(Type::Primitive("boolean"));
                }
                numeric_rank(&inner).map(promoted)
            }
            "binary_expression" => self.binary(expression),
            "ternary_expression" => self.conditional(expression),
            "switch_expression" => self.switch_result(expression),
            "array_initializer" => self.initializer(expression),
            kind => literal_type(kind, text),
        }
    }

    fn operand(&self, expression: Node, field: &'static str) -> Option<Type> {
        self.type_of(expression.field(field)?)
    }

    fn accessed_type(&self, expression: Node, text: &str) -> Option<Type> {
        if let Some(outer) = outer_this(text) {
            let name = self.class_name(expression, &outer)?;
            return Some(if self.as_declared {
                self.own_type(&name)
            } else {
                Type::class(&name)
            });
        }
        let object = expression.field("object")?;
        let field = self.file.text_of(expression.field("field")?);
        match self.receiver(object)? {
            Receiver::Value(Type::Array(_)) if field == "length" => Some(Type::Primitive("int")),
            Receiver::Value(owner @ (Type::Class(..) | Type::Variable(_))) => {
                self.field_of(&self.member_owner(object, owner, field, false), field)
            }
            Receiver::Static(owner) => self.field_of(&Type::class(&owner), field),
            Receiver::Value(_) => None,
        }
    }

    fn binary(&self, expression: Node) -> Option<Type> {
        let operator = self.file.text_of(expression.field("operator")?);
        if operator == "+" && self.string_spine(expression)? {
            return Some(Type::class(STRING));
        }
        if matches!(operator, "==" | "!=" | "<" | ">" | "<=" | ">=" | "&&" | "||") {
            return Some(Type::Primitive("boolean"));
        }
        let sides = [self.operand(expression, "left"), self.operand(expression, "right")];
        let string = Type::class(STRING);
        if operator == "+" && sides.iter().flatten().any(|side| *side == string) {
            return Some(string);
        }
        let [Some(left), Some(right)] = sides else {
            return None;
        };
        match operator {
            "<<" | ">>" | ">>>" => Some(promoted(u8::from(numeric_rank(&left)? == 1))),
            "&" | "|" | "^" if left == Type::Primitive("boolean") => Some(left),
            _ => Some(promoted(numeric_rank(&left)?.max(numeric_rank(&right)?))),
        }
    }
}
