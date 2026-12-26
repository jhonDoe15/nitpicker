//! The type of a conditional expression, `condition ? first : second`.
use crate::engine::source::{ancestor, parent};
use crate::java::fields::Fields;
use crate::java::types::expr::select::unboxed;
use crate::java::types::expr::{fits, widens};
use crate::java::types::model::{OBJECT, Type};
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

/// The node that holds an expression, past parentheses.
fn holder(expression: Node<'_>) -> Option<Node<'_>> {
    std::iter::successors(parent(expression), |node| parent(*node))
        .find(|node| node.kind() != "parenthesized_expression")
}

/// Whether the value of an expression is the result of a lambda.
fn is_lambda_result(holder: Node) -> bool {
    let scopes = ["lambda_expression", "method_declaration", "class_body"];
    holder.kind() == "lambda_expression"
        || (holder.kind() == "return_statement"
            && ancestor(holder, &scopes).is_some_and(|scope| scope.kind() == "lambda_expression"))
}

impl Resolver<'_> {
    pub(super) fn conditional(&self, expression: Node) -> Option<Type> {
        let first = self.operand(expression, "consequence");
        let second = self.operand(expression, "alternative");
        if let (Some(a), Some(b)) = (&first, &second) {
            match (unboxed(a), unboxed(b)) {
                (Some(x), Some(y)) if x == y => return Some(self.same_primitive(expression, (a, b), x)),
                (Some("boolean"), Some(_)) | (Some(_), Some("boolean")) => return None,
                (Some(x), Some(y)) => return Some(Type::Primitive(self.numeric(expression, (a, x), (b, y)))),
                (Some(x), None) if *b == Type::Null => return Some(Type::Primitive(x).boxed()),
                (None, Some(y)) if *a == Type::Null => return Some(Type::Primitive(y).boxed()),
                _ => {}
            }
        }
        let branches = [first.clone(), second.clone()];
        let joined = self.joined_type(first, second);
        let holder = holder(expression);
        if !holder.is_some_and(is_lambda_result) && self.claim(expression) {
            let is_cast = holder.is_some_and(|node| node.kind() == "cast_expression");
            let is_free = !is_cast && !self.fills_type_variable(expression);
            let wanted = is_free.then(|| self.target(expression, true)).flatten();
            self.busy.borrow_mut().remove(&expression.id());
            let is_array = |kind: &Type| matches!(kind, Type::Array(_));
            let fits = |wanted: &Type| {
                self.usable(expression, wanted)
                    && !matches!(wanted, Type::Primitive(_))
                    && branches
                        .iter()
                        .flatten()
                        .all(|branch| self.assignable(branch, wanted, false))
                    && (!joined.as_ref().is_some_and(is_array) || is_array(wanted))
            };
            if let Some(wanted) = wanted.filter(fits) {
                return Some(wanted);
            }
        }
        joined
    }

    /// The type of two branches with the same primitive type, boxed or not.
    fn same_primitive(&self, expression: Node, (a, b): (&Type, &Type), name: &'static str) -> Type {
        if a == b {
            return a.clone();
        }
        let wrapper = Type::Primitive(name).boxed();
        self.target(expression, false)
            .filter(|target| target.erased() == wrapper)
            .unwrap_or(Type::Primitive(name))
    }

    /// The type of two branches with different numeric types.
    fn numeric(&self, expression: Node, (a, x): (&Type, &'static str), (b, y): (&Type, &'static str)) -> &'static str {
        let narrow = |small: &str, other: &Type, field: &'static str| {
            *other == Type::Primitive("int")
                && expression
                    .field(field)
                    .and_then(|node| self.constant_number(node))
                    .is_some_and(|value| fits(&value, small))
        };
        if narrow(x, b, "alternative") {
            return x;
        }
        if narrow(y, a, "consequence") {
            return y;
        }
        if matches!((x, y), ("byte", "short") | ("short", "byte")) {
            return "short";
        }
        match if widens(x, y) { y } else { x } {
            "byte" | "short" | "char" => "int",
            wide => wide,
        }
    }

    /// The type both branches share.
    fn joined_type(&self, first: Option<Type>, second: Option<Type>) -> Option<Type> {
        match (first, second) {
            (Some(Type::Null), Some(Type::Null)) => Some(Type::class(OBJECT)),
            (Some(Type::Null), other) | (other, Some(Type::Null)) => other,
            (Some(a @ Type::Class(..)), Some(b @ Type::Class(..))) => {
                Some(self.shared(&a, &b)).filter(|kind| self.shared_as_declared(&a, &b, kind))
            }
            (Some(a), Some(b)) if self.as_declared && a != b && [&a, &b].contains(&&Type::class(OBJECT)) => {
                Some(Type::class(OBJECT))
            }
            (Some(a), Some(b)) if a.erased() == b.erased() => (a == b || !self.as_declared).then_some(a),
            (Some(a), Some(b)) => Some(self.shared(&a.boxed(), &b.boxed())),
            _ => None,
        }
    }
}
