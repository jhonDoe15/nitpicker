use super::{Entry, Kind, Node};
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, AssignmentTarget, ChainElement, Expression, ObjectPropertyKind, PropertyKey,
    SimpleAssignmentTarget, TemplateLiteral,
};
use oxc_span::GetSpan;

pub fn boxed(expression: &Expression) -> Box<Node> {
    Box::new(node(expression))
}

pub fn key_name(key: &PropertyKey) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => Some(identifier.name.to_string()),
        PropertyKey::StringLiteral(text) => text.value.as_str().map(str::to_string),
        PropertyKey::PrivateIdentifier(identifier) => Some(identifier.name.to_string()),
        _ => None,
    }
}

/// `.session(s)` and `.where(column, value)` after a Mongoose update belong to that update.
fn called(callee: Box<Node>, mut arguments: Vec<Node>, at: u32) -> Kind {
    let Some(method) = after_an_update(&callee, &arguments) else {
        return Kind::Call(callee, arguments);
    };
    let Kind::Member(inner, _) = callee.kind else {
        return Kind::Unknown;
    };
    let Kind::Call(update, mut given) = inner.kind else {
        return Kind::Unknown;
    };
    if method == "session" {
        let session = arguments.remove(0);
        given.truncate(2);
        let entry = Entry {
            at,
            key: Some("session".to_string()),
            value: session,
        };
        given.push(Node {
            at,
            kind: Kind::Object(vec![entry]),
        });
    } else {
        let value = arguments.remove(1);
        let Kind::Text(column) = arguments.remove(0).kind else {
            return Kind::Call(update, given);
        };
        let filter = given.remove(0);
        let spread = Entry {
            at,
            key: None,
            value: filter,
        };
        let entry = Entry {
            at,
            key: Some(column),
            value,
        };
        given.insert(
            0,
            Node {
                at,
                kind: Kind::Object(vec![spread, entry]),
            },
        );
    }
    Kind::Call(update, given)
}

fn after_an_update(callee: &Node, arguments: &[Node]) -> Option<&'static str> {
    const UPDATES: [&str; 4] = ["updateOne", "updateMany", "findOneAndUpdate", "findByIdAndUpdate"];
    let Kind::Member(inner, method) = &callee.kind else {
        return None;
    };
    let Kind::Call(update, given) = &inner.kind else {
        return None;
    };
    let Kind::Member(_, name) = &update.kind else {
        return None;
    };
    if !UPDATES.contains(&name.as_str()) || given.len() < 2 {
        return None;
    }
    match (method.as_str(), arguments) {
        ("session", [_]) => Some("session"),
        ("where", [column, _]) if matches!(column.kind, Kind::Text(_)) => Some("where"),
        _ => None,
    }
}

fn argument(argument: &Argument) -> Node {
    match argument {
        Argument::SpreadElement(spread) => Node {
            at: spread.span.start,
            kind: Kind::Spread(boxed(&spread.argument)),
        },
        other => other.as_expression().map_or_else(|| unknown(other.span().start), node),
    }
}

pub fn unknown(at: u32) -> Node {
    Node {
        at,
        kind: Kind::Unknown,
    }
}

fn entry(property: &ObjectPropertyKind) -> Entry {
    match property {
        ObjectPropertyKind::ObjectProperty(property) => Entry {
            at: property.span.start,
            key: key_name(&property.key),
            value: node(&property.value),
        },
        ObjectPropertyKind::SpreadProperty(spread) => Entry {
            at: spread.span.start,
            key: None,
            value: node(&spread.argument),
        },
    }
}

fn quasis(template: &TemplateLiteral) -> (Vec<String>, Vec<Node>) {
    let texts = template.quasis.iter().map(|quasi| quasi.value.raw.to_string());
    (texts.collect(), template.expressions.iter().map(node).collect())
}

fn element(element: &ArrayExpressionElement) -> Node {
    match element {
        ArrayExpressionElement::SpreadElement(spread) => Node {
            at: spread.span.start,
            kind: Kind::Spread(boxed(&spread.argument)),
        },
        other => other.as_expression().map_or_else(|| unknown(other.span().start), node),
    }
}

fn simple_target(target: &SimpleAssignmentTarget) -> Node {
    let at = target.span().start;
    let kind = match target {
        SimpleAssignmentTarget::AssignmentTargetIdentifier(identifier) => Kind::Name(identifier.name.to_string()),
        SimpleAssignmentTarget::StaticMemberExpression(member) => {
            Kind::Member(boxed(&member.object), member.property.name.to_string())
        }
        SimpleAssignmentTarget::ComputedMemberExpression(member) => {
            Kind::Index(boxed(&member.object), boxed(&member.expression))
        }
        other => other
            .get_expression()
            .map_or(Kind::Unknown, |expression| node(expression).kind),
    };
    Node { at, kind }
}

fn target(target: &AssignmentTarget) -> Option<Node> {
    target.as_simple_assignment_target().map(simple_target)
}

fn chained(element: &ChainElement) -> Kind {
    match element {
        ChainElement::CallExpression(call) => called(
            boxed(&call.callee),
            call.arguments.iter().map(argument).collect(),
            call.span.start,
        ),
        ChainElement::TSNonNullExpression(inner) => node(&inner.expression).kind,
        ChainElement::StaticMemberExpression(member) => {
            Kind::Member(boxed(&member.object), member.property.name.to_string())
        }
        ChainElement::ComputedMemberExpression(member) => Kind::Index(boxed(&member.object), boxed(&member.expression)),
        ChainElement::PrivateFieldExpression(member) => {
            Kind::Member(boxed(&member.object), member.field.name.to_string())
        }
    }
}

/// A value written out in the code; anything else is not followed.
fn literal(expression: &Expression) -> Kind {
    match expression {
        Expression::NumericLiteral(number) => Kind::Number(number.value),
        Expression::BooleanLiteral(boolean) => Kind::Bool(boolean.value),
        Expression::NullLiteral(_) => Kind::Null,
        Expression::StringLiteral(text) => Kind::Text(text.value.as_str().unwrap_or_default().to_string()),
        Expression::TemplateLiteral(template) => {
            let (texts, holes) = quasis(template);
            Kind::Template(texts, holes)
        }
        Expression::TaggedTemplateExpression(tagged) => {
            let (texts, holes) = quasis(&tagged.quasi);
            Kind::Tagged(boxed(&tagged.tag), texts, holes)
        }
        _ => Kind::Unknown,
    }
}

pub fn node(expression: &Expression) -> Node {
    let expression = expression.get_inner_expression();
    let at = expression.span().start;
    let kind = match expression {
        Expression::Identifier(identifier) => Kind::Name(identifier.name.to_string()),
        Expression::ThisExpression(_) => Kind::This,
        Expression::StaticMemberExpression(member) => {
            Kind::Member(boxed(&member.object), member.property.name.to_string())
        }
        Expression::PrivateFieldExpression(member) => {
            Kind::Member(boxed(&member.object), member.field.name.to_string())
        }
        Expression::ComputedMemberExpression(member) => Kind::Index(boxed(&member.object), boxed(&member.expression)),
        Expression::CallExpression(call) => called(
            boxed(&call.callee),
            call.arguments.iter().map(argument).collect(),
            call.span.start,
        ),
        Expression::NewExpression(new) => Kind::New(boxed(&new.callee), new.arguments.iter().map(argument).collect()),
        Expression::ChainExpression(chain) => chained(&chain.expression),
        Expression::ObjectExpression(object) => Kind::Object(object.properties.iter().map(entry).collect()),
        Expression::ArrayExpression(array) => Kind::Array(array.elements.iter().map(element).collect()),
        Expression::BinaryExpression(binary) => {
            Kind::Binary(binary.operator.as_str(), boxed(&binary.left), boxed(&binary.right))
        }
        Expression::LogicalExpression(logical) => Kind::Logical(boxed(&logical.left), boxed(&logical.right)),
        Expression::ConditionalExpression(choice) => {
            Kind::Choice(boxed(&choice.test), boxed(&choice.consequent), boxed(&choice.alternate))
        }
        Expression::UnaryExpression(unary) if unary.operator.as_str() == "delete" => {
            Kind::Delete(boxed(&unary.argument))
        }
        Expression::UnaryExpression(unary) => Kind::Negated(boxed(&unary.argument)),
        Expression::AwaitExpression(awaited) => Kind::Await(boxed(&awaited.argument)),
        Expression::ArrowFunctionExpression(arrow) => Kind::Function(super::declarations::arrow(arrow)),
        Expression::FunctionExpression(function) => Kind::Function(super::declarations::function(function, "")),
        Expression::AssignmentExpression(assignment) => {
            let value = boxed(&assignment.right);
            match target(&assignment.left) {
                Some(target) => Kind::Assign(Box::new(target), assignment.operator.as_str(), value),
                None => Kind::Many(vec![*value]),
            }
        }
        Expression::UpdateExpression(update) => {
            Kind::Step(Box::new(simple_target(&update.argument)), update.operator.as_str())
        }
        Expression::SequenceExpression(sequence) => Kind::Many(sequence.expressions.iter().map(node).collect()),
        Expression::JSXElement(element) => Kind::Element(Box::new(super::markup::element(element))),
        Expression::JSXFragment(fragment) => Kind::Many(super::markup::children(&fragment.children)),
        other => literal(other),
    };
    Node { at, kind }
}
