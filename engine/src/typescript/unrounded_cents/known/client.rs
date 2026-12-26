use super::Known;
use crate::typescript::support::nodes::Nodes;
use crate::typescript::unrounded_cents::known::schema::key_name;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, AssignmentTarget, Expression, IdentifierReference, Statement, TSType, TSTypeAnnotation};
use oxc_span::GetSpan;
use std::collections::HashMap;

const PACKAGES: [(&str, &str); 7] = [
    ("stripe", "Stripe"),
    ("razorpay", "Razorpay"),
    ("paystack", "Paystack"),
    ("react-paystack", "Paystack"),
    ("@paystack/inline-js", "Paystack"),
    ("square", "Square"),
    ("@adyen/api-library", "Adyen"),
];
const HOSTS: [(&str, &str); 6] = [
    ("api.stripe.com", "Stripe"),
    ("api.razorpay.com", "Razorpay"),
    ("api.paystack.co", "Paystack"),
    ("squareup.com", "Square"),
    (".adyen.com", "Adyen"),
    ("klarna.com", "Klarna"),
];

pub fn service_of(source: &str) -> Option<&'static str> {
    PACKAGES
        .iter()
        .find(|(package, _)| *package == source)
        .map(|(_, service)| *service)
}

pub type Imported = HashMap<String, &'static str>;

pub fn packages(nodes: &Nodes) -> Imported {
    let mut found = Imported::new();
    let program = nodes.semantic.nodes().iter().find_map(|node| match node.kind() {
        AstKind::Program(program) => Some(program),
        _ => None,
    });
    for statement in program.iter().flat_map(|program| &program.body) {
        if let Statement::ImportDeclaration(import) = statement
            && let Some(service) = import.source.value.as_str().and_then(service_of)
        {
            for specifier in import.specifiers.iter().flatten() {
                found.insert(specifier.local().name.to_string(), service);
            }
        }
    }
    for node in nodes.semantic.nodes().iter() {
        if let AstKind::VariableDeclarator(declarator) = node.kind()
            && let Some(name) = declarator.id.get_binding_identifier()
            && let Some(service) = declarator.init.as_ref().and_then(required)
        {
            found.insert(name.name.to_string(), service);
        }
    }
    found
}

fn required(expression: &Expression) -> Option<&'static str> {
    let Expression::CallExpression(call) = expression.without_parentheses() else {
        return None;
    };
    match (
        callee(&call.callee)?,
        call.arguments.first().and_then(Argument::as_expression)?,
    ) {
        ((None, "require"), Expression::StringLiteral(source)) => service_of(source.value.as_str()?),
        ((None, wrapper), inner) if wrapper.starts_with("__import") || wrapper.starts_with("_interop") => {
            required(inner)
        }
        _ => None,
    }
}

pub fn of_value(expression: &Expression, imported: &Imported) -> Option<&'static str> {
    let made = match expression.get_inner_expression() {
        Expression::NewExpression(made) => &made.callee,
        Expression::CallExpression(call) => {
            return required(expression).or_else(|| constructed(&call.callee, imported));
        }
        _ => return None,
    };
    constructed(made, imported)
}

fn constructed(made: &Expression, imported: &Imported) -> Option<&'static str> {
    match made.without_parentheses() {
        Expression::CallExpression(call) => required(made).or_else(|| constructed(&call.callee, imported)),
        Expression::Identifier(name) => imported.get(name.name.as_str()).copied(),
        Expression::StaticMemberExpression(member) => match member.object.without_parentheses() {
            Expression::Identifier(object) if object.name == "window" => {
                service_of(&member.property.name.to_ascii_lowercase())
            }
            Expression::Identifier(object) => imported.get(object.name.as_str()).copied(),
            _ => None,
        },
        _ => None,
    }
}

fn named_after(name: &str, imported: &Imported) -> Option<&'static str> {
    let name = name.to_ascii_lowercase();
    imported
        .values()
        .copied()
        .find(|service| name.contains(&service.to_ascii_lowercase()))
}

fn typed(annotation: Option<&TSTypeAnnotation>, imported: &Imported) -> Option<&'static str> {
    match &annotation?.type_annotation {
        TSType::TSTypeReference(found) => match &found.type_name {
            oxc_ast::ast::TSTypeName::IdentifierReference(name) => imported.get(name.name.as_str()).copied(),
            _ => None,
        },
        _ => None,
    }
}

fn root<'b>(expression: &'b Expression<'b>) -> Option<(Option<&'b IdentifierReference<'b>>, &'b str)> {
    match expression.without_parentheses() {
        Expression::Identifier(name) => Some((Some(name), name.name.as_str())),
        Expression::StaticMemberExpression(member) => match member.object.without_parentheses() {
            Expression::ThisExpression(_) => Some((None, member.property.name.as_str())),
            object => root(object),
        },
        Expression::CallExpression(call) => root(&call.callee),
        _ => None,
    }
}

fn of_field(nodes: &Nodes, field: &str, imported: &Imported) -> Option<&'static str> {
    let declared = nodes.semantic.nodes().iter().find_map(|node| match node.kind() {
        AstKind::AssignmentExpression(assignment) => match &assignment.left {
            AssignmentTarget::StaticMemberExpression(member)
                if member.property.name == field && matches!(member.object, Expression::ThisExpression(_)) =>
            {
                of_value(&assignment.right, imported)
            }
            _ => None,
        },
        AstKind::FormalParameter(parameter)
            if parameter
                .pattern
                .get_binding_identifier()
                .is_some_and(|name| name.name == field) =>
        {
            typed(parameter.type_annotation.as_deref(), imported)
        }
        AstKind::PropertyDefinition(property) if key_name(&property.key).is_some_and(|name| name == field) => {
            let made = property.value.as_ref().and_then(|value| of_value(value, imported));
            made.or_else(|| typed(property.type_annotation.as_deref(), imported))
        }
        _ => None,
    });
    declared.or_else(|| named_after(field, imported))
}

fn of_name(nodes: &Nodes, known: &Known, name: &IdentifierReference, imported: &Imported) -> Option<&'static str> {
    let declared = nodes.symbol(name).and_then(|symbol| match nodes.declaration(symbol) {
        AstKind::VariableDeclarator(declarator) => declarator.init.as_ref().and_then(|init| of_value(init, imported)),
        AstKind::FormalParameter(parameter) => typed(parameter.type_annotation.as_deref(), imported),
        AstKind::ImportSpecifier(_) | AstKind::ImportDefaultSpecifier(_) => known.client(name.name.as_str()),
        _ => None,
    });
    declared.or_else(|| named_after(name.name.as_str(), imported))
}

fn of_address(nodes: &Nodes, arguments: &[Argument]) -> Option<&'static str> {
    let first = arguments.first()?.as_expression()?;
    let written = nodes.text(first.span());
    let text = match first {
        Expression::Identifier(name) => nodes.initializer(name).map_or(written, |init| nodes.text(init.span())),
        _ => written,
    };
    HOSTS
        .iter()
        .find(|(host, _)| text.contains(host))
        .map(|(_, service)| *service)
}

pub fn of_call<'b>(
    nodes: &Nodes<'b>,
    known: &Known,
    called: &'b Expression<'b>,
    arguments: &[Argument],
) -> Option<&'static str> {
    let imported = known.packages();
    if let Some(found) = of_address(nodes, arguments) {
        return Some(found);
    }
    if let Expression::StaticMemberExpression(member) = called.without_parentheses()
        && matches!(member.object.without_parentheses(), Expression::Identifier(object) if object.name == "window")
    {
        return service_of(&member.property.name.to_ascii_lowercase());
    }
    match root(called)? {
        (Some(name), _) => of_name(nodes, known, name, imported),
        (None, field) => of_field(nodes, field, imported),
    }
}

pub fn amount_field(service: &str, name: &str, parent: Option<&str>) -> bool {
    match service {
        "Stripe" => matches!(
            name,
            "amount" | "unit_amount" | "amount_off" | "application_fee_amount" | "flat_amount"
        ),
        "Razorpay" | "Paystack" => name == "amount",
        "Square" => name == "amount" && parent.is_some_and(is_money),
        "Adyen" => name == "value" && parent == Some("amount"),
        "Klarna" => matches!(
            name,
            "unit_price" | "total_amount" | "order_amount" | "total_tax_amount" | "order_tax_amount"
        ),
        _ => false,
    }
}

fn is_money(object: &str) -> bool {
    object.ends_with("Money") || object.ends_with("_money")
}

pub fn callee<'b>(expression: &'b Expression<'b>) -> Option<(Option<&'b str>, &'b str)> {
    match expression.without_parentheses() {
        Expression::Identifier(name) => Some((None, name.name.as_str())),
        Expression::StaticMemberExpression(member) => {
            let object = match member.object.without_parentheses() {
                Expression::Identifier(object) => Some(object.name.as_str()),
                _ => Some(""),
            };
            Some((object, member.property.name.as_str()))
        }
        _ => None,
    }
}
