//! The javac tree kinds the inliner asks about, read from tree-sitter nodes: the tree a use hangs from, the kind of a
//! replacement or an argument, and whether they need parentheses (`Inliner.inliningRequiresParentheses`,
//! `ASTHelpers.requiresParentheses`, `OperatorPrecedence`).
use crate::engine::source::{children, named_children, parent};
use tree_sitter::Node;

/// The javac tree a use hangs from, as far as the inliner tells them apart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Parent<'t> {
    /// An expression statement: the statement node, which a `for` header's parts do not have.
    Statement(Option<Node<'t>>),
    Return,
    /// The initializer of a variable.
    Initializer,
    /// The right side of a plain assignment.
    Assigned,
    /// An argument of a call or `new`.
    Argument,
    MemberSelect,
    Cast {
        primitive: bool,
    },
    /// An operator with javac's precedence, the higher the tighter.
    Operator(u8),
    Other,
}

impl Parent<'_> {
    fn precedence(self) -> Option<u8> {
        match self {
            Parent::Cast { .. } => Some(12),
            Parent::Assigned => Some(0),
            Parent::Operator(level) => Some(level),
            _ => None,
        }
    }
}

fn binary_precedence(operator: &str) -> Option<u8> {
    Some(match operator {
        "*" | "/" | "%" => 11,
        "+" | "-" => 10,
        "<<" | ">>" | ">>>" => 9,
        "<" | ">" | "<=" | ">=" => 8,
        "==" | "!=" => 7,
        "&" => 6,
        "^" => 5,
        "|" => 4,
        "&&" => 3,
        "||" => 2,
        _ => return None,
    })
}

fn operator(node: Node) -> Option<Node> {
    node.child_by_field_name("operator")
}

fn text<'s>(source: &'s str, node: Node) -> &'s str {
    &source[node.byte_range()]
}

/// A switch used as an expression: an expression rule of it is a `yield`, not an expression statement.
fn switch_expression(rule: Node) -> bool {
    let Some(switch) = parent(rule).and_then(parent) else {
        return true;
    };
    let holder = parent(switch).map(|up| up.kind());
    !matches!(
        holder,
        Some(
            "block"
                | "constructor_body"
                | "switch_block_statement_group"
                | "labeled_statement"
                | "if_statement"
                | "while_statement"
                | "for_statement"
                | "enhanced_for_statement"
                | "do_statement"
                | "program"
                | "switch_rule"
        )
    )
}

/// The javac tree around a call, `new` or method reference; `None` when the engine cannot tell it.
pub fn parent_of<'t>(source: &str, node: Node<'t>) -> Option<Parent<'t>> {
    let up = parent(node)?;
    let field = |name: &str| up.child_by_field_name(name) == Some(node);
    Some(match up.kind() {
        "expression_statement" => match parent(up) {
            Some(rule) if rule.kind() == "switch_rule" && switch_expression(rule) => Parent::Other,
            _ => Parent::Statement(Some(up)),
        },
        "for_statement" if field("condition") => Parent::Other,
        "for_statement" => Parent::Statement(None),
        "return_statement" => Parent::Return,
        "variable_declarator" | "resource" if field("value") => Parent::Initializer,
        "assignment_expression" if field("right") => match operator(up).map(|word| text(source, word)) {
            Some("=") => Parent::Assigned,
            _ => Parent::Operator(0),
        },
        "argument_list"
            if parent(up).is_some_and(|call| {
                matches!(
                    call.kind(),
                    "method_invocation"
                        | "object_creation_expression"
                        | "explicit_constructor_invocation"
                        | "enum_constant"
                )
            }) =>
        {
            Parent::Argument
        }
        "binary_expression" => Parent::Operator(binary_precedence(text(source, operator(up)?))?),
        "instanceof_expression" => Parent::Operator(8),
        "cast_expression" if field("value") => {
            let kind = up.child_by_field_name("type")?;
            Parent::Cast {
                primitive: matches!(kind.kind(), "integral_type" | "floating_point_type" | "boolean_type"),
            }
        }
        "field_access" | "method_invocation" | "explicit_constructor_invocation" if field("object") => {
            Parent::MemberSelect
        }
        _ => Parent::Other,
    })
}

/// A string literal, or string literals joined by `+` without parentheses, which javac's parser folds into one.
fn string_literals(node: Node) -> bool {
    match node.kind() {
        "string_literal" => true,
        "binary_expression" => {
            let plus = children(node).iter().any(|part| part.kind() == "+");
            plus && node.child_by_field_name("left").is_some_and(string_literals)
                && node
                    .child_by_field_name("right")
                    .is_some_and(|right| right.kind() == "string_literal")
        }
        _ => false,
    }
}

/// `-1` written in decimal: javac's parser makes it one literal.
fn negative_literal(source: &str, node: Node) -> bool {
    let parts = named_children(node);
    node.kind() == "unary_expression"
        && operator(node).is_some_and(|word| text(source, word) == "-")
        && parts.last().is_some_and(|operand| {
            operand.kind() == "decimal_integer_literal" && !text(source, *operand).starts_with('0')
        })
}

/// The javac kind of an expression, as far as the parentheses questions go.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Identifier, member select, call, array access, parentheses, `new` of a class, method reference.
    Plain,
    /// A literal; `true` for string literals joined by `+`.
    Literal(bool),
    /// A unary operator, with its precedence for `++` and `--`; `true` for `+` and `-`.
    Unary(Option<u8>, bool),
    Operator(u8),
    Lambda,
    Other,
}

pub fn kind_of(source: &str, node: Node) -> Kind {
    if string_literals(node) {
        return Kind::Literal(node.kind() == "binary_expression");
    }
    if negative_literal(source, node) {
        return Kind::Literal(false);
    }
    match node.kind() {
        "identifier"
        | "this"
        | "super"
        | "field_access"
        | "class_literal"
        | "method_invocation"
        | "array_access"
        | "parenthesized_expression"
        | "object_creation_expression"
        | "method_reference" => Kind::Plain,
        "decimal_integer_literal"
        | "hex_integer_literal"
        | "octal_integer_literal"
        | "binary_integer_literal"
        | "decimal_floating_point_literal"
        | "hex_floating_point_literal"
        | "true"
        | "false"
        | "character_literal"
        | "null_literal" => Kind::Literal(false),
        "binary_expression" => operator(node)
            .and_then(|word| binary_precedence(text(source, word)))
            .map_or(Kind::Other, Kind::Operator),
        "instanceof_expression" => Kind::Operator(8),
        "cast_expression" => Kind::Operator(12),
        "assignment_expression" => Kind::Operator(0),
        "update_expression" => {
            let prefix = children(node)
                .first()
                .is_some_and(|first| matches!(first.kind(), "++" | "--"));
            Kind::Unary(Some(if prefix { 13 } else { 14 }), false)
        }
        "unary_expression" => Kind::Unary(
            None,
            operator(node).is_some_and(|word| matches!(text(source, word), "+" | "-")),
        ),
        "lambda_expression" => Kind::Lambda,
        _ => Kind::Other,
    }
}

impl Kind {
    fn precedence(self) -> Option<u8> {
        match self {
            Kind::Operator(level) | Kind::Unary(Some(level), _) => Some(level),
            _ => None,
        }
    }
}

/// `inliningRequiresParentheses`: whether the replacement, of kind `replacement`, goes in parentheses where the use was.
pub fn inlining_requires_parentheses(around: Parent, replacement: Kind) -> bool {
    if let (Some(inner), Some(outer)) = (replacement.precedence(), around.precedence()) {
        return outer > inner;
    }
    if matches!(
        around,
        Parent::Return | Parent::Statement(_) | Parent::Initializer | Parent::Assigned | Parent::Argument
    ) {
        return false;
    }
    match replacement {
        Kind::Plain => false,
        Kind::Unary(..) => around == Parent::MemberSelect,
        _ => true,
    }
}

/// `ASTHelpers.requiresParentheses` for an argument; the path it reads is the use's, not the argument's.
pub fn argument_requires_parentheses(argument: Kind, around: Parent) -> bool {
    match argument {
        Kind::Plain | Kind::Lambda => false,
        Kind::Literal(joined) => joined,
        Kind::Unary(_, sign) => sign && matches!(around, Parent::Cast { primitive: false }),
        Kind::Operator(_) | Kind::Other => true,
    }
}

/// `SideEffectAnalysis.hasSideEffect`: a call, `new`, compound assignment or `++`/`--` anywhere in the expression.
pub fn has_side_effect(source: &str, node: Node) -> bool {
    let effect = match node.kind() {
        "method_invocation"
        | "object_creation_expression"
        | "explicit_constructor_invocation"
        | "update_expression" => true,
        "assignment_expression" => operator(node).is_some_and(|word| text(source, word) != "="),
        _ => false,
    };
    effect
        || named_children(node)
            .into_iter()
            .any(|part| has_side_effect(source, part))
}
