//! What a switched value is declared as, and the types of the properties that a module declares.
use super::super::model::{Field, Over};
use oxc_ast::AstKind;
use oxc_ast::ast::{
    BindingPattern, Expression, IdentifierReference, ObjectPattern, PropertyKey, TSSignature, TSType, TSTypeName,
};
use oxc_semantic::{NodeId, Semantic, SymbolId};

const MAX_STEPS: usize = 6;
/// Types that keep the properties of the type they are given.
const WRAPPERS: [&str; 6] = ["Readonly", "Partial", "Required", "NonNullable", "Pick", "Omit"];

fn text(key: &PropertyKey) -> Option<String> {
    Some(key.static_name()?.as_str()?.to_string())
}

fn name_of(name: &TSTypeName) -> Option<String> {
    match name {
        TSTypeName::IdentifierReference(name) => Some(name.name.to_string()),
        TSTypeName::QualifiedName(name) => Some(format!("{}.{}", name_of(&name.left)?, name.right.name)),
        TSTypeName::ThisExpression(_) => None,
    }
}

fn written(kind: &TSType) -> Over {
    match kind {
        TSType::TSParenthesizedType(inner) => written(&inner.type_annotation),
        TSType::TSUnionType(all) => {
            let empty = |each: &&TSType| !matches!(each, TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_));
            let mut left = all.types.iter().filter(empty);
            match (left.next(), left.next()) {
                (Some(only), None) => written(only),
                _ => Over::Other,
            }
        }
        TSType::TSTypeReference(named) => {
            let Some(name) = name_of(&named.type_name) else {
                return Over::Other;
            };
            match named.type_arguments.as_ref().and_then(|given| given.params.first()) {
                Some(first) if WRAPPERS.contains(&name.as_str()) => written(first),
                _ => Over::Type(name),
            }
        }
        TSType::TSIntersectionType(_) => Over::Unknown,
        _ => Over::Other,
    }
}

/// The property of a type that is written in place, or of a named one.
fn property(kind: &TSType, name: &str) -> Over {
    let TSType::TSTypeLiteral(literal) = kind else {
        return written(kind).member(name);
    };
    let mut own = literal.members.iter().filter_map(|member| match member {
        TSSignature::TSPropertySignature(property) if text(&property.key).as_deref() == Some(name) => property
            .type_annotation
            .as_ref()
            .map(|annotation| written(&annotation.type_annotation)),
        _ => None,
    });
    own.next().unwrap_or(Over::Other)
}

fn key_of(pattern: &ObjectPattern, symbol: SymbolId) -> Option<String> {
    let holds = |value: &BindingPattern| {
        let value = if let BindingPattern::AssignmentPattern(with) = value {
            &with.left
        } else {
            value
        };
        matches!(value, BindingPattern::BindingIdentifier(id) if id.symbol_id.get() == Some(symbol))
    };
    let property = pattern.properties.iter().find(|property| holds(&property.value))?;
    text(&property.key)
}

/// What a name is bound to by a pattern whose whole value has the type or the initializer.
fn bound(
    semantic: &Semantic,
    symbol: SymbolId,
    to: (&BindingPattern, Option<&TSType>, Option<&Expression>),
    step: usize,
) -> Over {
    let (pattern, kind, value) = to;
    match pattern {
        BindingPattern::BindingIdentifier(_) => match (kind, value) {
            (Some(kind), _) => written(kind),
            (None, Some(value)) => over(semantic, value, step + 1),
            _ => Over::Unknown,
        },
        BindingPattern::AssignmentPattern(with) => bound(semantic, symbol, (&with.left, kind, None), step),
        BindingPattern::ObjectPattern(object) => {
            let Some(key) = key_of(object, symbol) else {
                return Over::Unknown;
            };
            match (kind, value) {
                (Some(kind), _) => property(kind, &key),
                (None, Some(value)) => over(semantic, value, step + 1).member(&key),
                _ => Over::Unknown.member(&key),
            }
        }
        BindingPattern::ArrayPattern(_) => match value.map(Expression::get_inner_expression) {
            Some(Expression::CallExpression(call)) => {
                let given = call.type_arguments.as_ref().and_then(|given| given.params.first());
                given.map_or_default(written)
            }
            _ => Over::Unknown,
        },
    }
}

fn named(semantic: &Semantic, name: &IdentifierReference, step: usize) -> Over {
    let symbol = name
        .reference_id
        .get()
        .and_then(|id| semantic.scoping().get_reference(id).symbol_id());
    let Some(symbol) = symbol.filter(|_| step < MAX_STEPS) else {
        return Over::Unknown;
    };
    let declaration = semantic.scoping().symbol_declaration(symbol);
    match semantic.nodes().kind(declaration) {
        AstKind::VariableDeclarator(one) => {
            let kind = one
                .type_annotation
                .as_ref()
                .map(|annotation| &annotation.type_annotation);
            bound(semantic, symbol, (&one.id, kind, one.init.as_ref()), step)
        }
        AstKind::FormalParameter(one) => {
            let kind = one
                .type_annotation
                .as_ref()
                .map(|annotation| &annotation.type_annotation);
            bound(semantic, symbol, (&one.pattern, kind, None), step)
        }
        AstKind::Function(function) => {
            let kind = function
                .return_type
                .as_ref()
                .map(|annotation| written(&annotation.type_annotation));
            kind.unwrap_or_default()
        }
        _ => Over::Unknown,
    }
}

/// The value that a property is taken from; a chain is not followed.
fn owner(semantic: &Semantic, object: &Expression, step: usize) -> Over {
    match object.get_inner_expression() {
        Expression::Identifier(name) => match named(semantic, name, step) {
            Over::Member { .. } => Over::Unknown,
            found => found,
        },
        _ => Over::Unknown,
    }
}

pub fn over(semantic: &Semantic, value: &Expression, step: usize) -> Over {
    match value {
        Expression::ParenthesizedExpression(inner) => over(semantic, &inner.expression, step),
        Expression::TSNonNullExpression(inner) => over(semantic, &inner.expression, step),
        Expression::TSSatisfiesExpression(inner) => over(semantic, &inner.expression, step),
        Expression::TSAsExpression(cast) => written(&cast.type_annotation),
        Expression::Identifier(name) => named(semantic, name, step),
        Expression::LogicalExpression(either) => over(semantic, &either.left, step),
        Expression::StaticMemberExpression(member) => match &member.object {
            Expression::Identifier(name) => annotated(semantic, name).map_or_else(
                || owner(semantic, &member.object, step).member(&member.property.name),
                |kind| property(kind, &member.property.name),
            ),
            object => owner(semantic, object, step).member(&member.property.name),
        },
        Expression::ChainExpression(chain) => match chain.expression.as_member_expression() {
            Some(member) => match member.static_property_name().and_then(oxc_str::JSStr::as_str) {
                Some(name) => owner(semantic, member.object(), step).member(name),
                None => Over::Unknown,
            },
            None => Over::Unknown,
        },
        Expression::CallExpression(call) => match call.callee.get_inner_expression() {
            Expression::Identifier(name) if step < MAX_STEPS => {
                if declared_function(semantic, name) {
                    named(semantic, name, step)
                } else {
                    Over::Unknown
                }
            }
            Expression::StaticMemberExpression(member) => {
                owner(semantic, &member.object, step).member(&member.property.name)
            }
            _ => Over::Unknown,
        },
        _ => Over::Unknown,
    }
}

fn declaration<'a>(semantic: &Semantic<'a>, name: &IdentifierReference) -> Option<AstKind<'a>> {
    let symbol = semantic.scoping().get_reference(name.reference_id.get()?).symbol_id()?;
    Some(semantic.nodes().kind(semantic.scoping().symbol_declaration(symbol)))
}

fn declared_function(semantic: &Semantic, name: &IdentifierReference) -> bool {
    matches!(declaration(semantic, name), Some(AstKind::Function(_)))
}

fn annotated<'a>(semantic: &Semantic<'a>, name: &IdentifierReference) -> Option<&'a TSType<'a>> {
    let (pattern, annotation) = match declaration(semantic, name)? {
        AstKind::VariableDeclarator(one) => (&one.id, one.type_annotation.as_ref()?),
        AstKind::FormalParameter(one) => (&one.pattern, one.type_annotation.as_ref()?),
        _ => return None,
    };
    matches!(pattern, BindingPattern::BindingIdentifier(_)).then_some(&annotation.type_annotation)
}

fn owner_name(semantic: &Semantic, id: NodeId) -> String {
    let mut around = semantic.nodes().ancestors(id).map(oxc_semantic::AstNode::kind);
    let name = around.find_map(|kind| match kind {
        AstKind::TSInterfaceDeclaration(interface) => Some(interface.id.name.to_string()),
        AstKind::TSTypeAliasDeclaration(alias) => Some(alias.id.name.to_string()),
        AstKind::Class(class) => class.id.as_ref().map(|id| id.name.to_string()),
        _ => None,
    });
    name.unwrap_or_default()
}

pub fn fields(semantic: &Semantic, file: &str) -> Vec<Field> {
    let mut found = Vec::new();
    for node in semantic.nodes().iter() {
        let (key, annotation) = match node.kind() {
            AstKind::TSPropertySignature(property) => (&property.key, &property.type_annotation),
            AstKind::PropertyDefinition(property) => (&property.key, &property.type_annotation),
            AstKind::TSMethodSignature(method) => (&method.key, &method.return_type),
            AstKind::MethodDefinition(method) => (&method.key, &method.value.return_type),
            _ => continue,
        };
        let Some(name) = text(key) else { continue };
        let over = annotation
            .as_ref()
            .map_or_default(|annotation| written(&annotation.type_annotation));
        let (owner, name) = (owner_name(semantic, node.id()), name);
        found.push(Field {
            owner,
            name,
            over,
            file: file.to_string(),
        });
    }
    found
}
