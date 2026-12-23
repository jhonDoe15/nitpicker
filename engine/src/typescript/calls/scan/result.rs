//! Whether a function builds a value of its own for its callers (#5046): not nothing, not `this`, not what a type
//! parameter or a call it forwards stands for.
use crate::context::calls::{Built, Parameter};
use oxc_ast::AstKind;
use oxc_ast::ast::TSTypeParameterDeclaration;
use oxc_ast::ast::{Expression, ObjectPropertyKind, TSSignature, TSType, TSTypeAnnotation, TSTypeName};
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use std::collections::HashMap;

/// The members that report a failure, in the order a message names them.
const FAILURES: &[&str] = &["error", "errors", "failure", "failed", "ok", "success"];

#[derive(Default)]
struct Returned {
    any: bool,
    plain: bool,
    /// The names returned as they are, and whether anything else is returned.
    names: Vec<String>,
    other: bool,
    members: Vec<String>,
}

/// What each function of a file returns, by the offset the function starts at.
pub(super) struct Returns(HashMap<u32, Returned>);

pub(super) fn generics(declared: Option<&TSTypeParameterDeclaration>) -> Vec<String> {
    declared
        .into_iter()
        .flat_map(|list| &list.params)
        .map(|one| one.name.name.to_string())
        .collect()
}

/// A value that is plainly one: written out, computed or a name, never a call or `this`.
fn plain(value: &Expression) -> bool {
    match value.get_inner_expression() {
        Expression::ObjectExpression(_) | Expression::ArrayExpression(_) => true,
        Expression::NewExpression(it) => !matches!(&it.callee, Expression::Identifier(of) if of.name == "Promise"),
        Expression::StringLiteral(_) | Expression::NumericLiteral(_) | Expression::BooleanLiteral(_) => true,
        Expression::BigIntLiteral(_) | Expression::TemplateLiteral(_) | Expression::BinaryExpression(_) => true,
        Expression::UnaryExpression(it) => !it.operator.is_void(),
        Expression::Identifier(it) => it.name != "undefined",
        Expression::ConditionalExpression(it) => plain(&it.consequent) && plain(&it.alternate),
        Expression::StaticMemberExpression(_) | Expression::ComputedMemberExpression(_) => true,
        _ => false,
    }
}

fn members(value: &Expression) -> Vec<String> {
    let Expression::ObjectExpression(object) = value.get_inner_expression() else {
        return Vec::new();
    };
    let named = |property: &ObjectPropertyKind| match property {
        ObjectPropertyKind::ObjectProperty(it) => {
            it.key.static_name().and_then(|name| name.as_str().map(str::to_string))
        }
        ObjectPropertyKind::SpreadProperty(_) => None,
    };
    object.properties.iter().filter_map(named).collect()
}

impl Returned {
    fn take(&mut self, value: &Expression) {
        let inner = value.get_inner_expression();
        let nothing = matches!(inner, Expression::Identifier(it) if it.name == "undefined")
            || matches!(inner, Expression::UnaryExpression(it) if it.operator.is_void())
            || matches!(inner, Expression::ThisExpression(_));
        self.any |= !nothing;
        self.plain |= plain(value);
        match inner {
            Expression::Identifier(it) => self.names.push(it.name.to_string()),
            _ => self.other |= !nothing,
        }
        self.members.extend(members(value));
    }
}

/// Whether the written type is a value of its own, and the members it lists.
fn written(written: &TSType, generics: &[String], listed: &mut Vec<String>) -> bool {
    match written {
        TSType::TSVoidKeyword(_) | TSType::TSNeverKeyword(_) | TSType::TSUndefinedKeyword(_) => false,
        TSType::TSAnyKeyword(_) | TSType::TSUnknownKeyword(_) | TSType::TSNullKeyword(_) => false,
        TSType::TSThisType(_) | TSType::TSTypePredicate(_) => false,
        TSType::TSUnionType(union) => union.types.iter().any(|one| self::written(one, generics, listed)),
        TSType::TSTypeLiteral(literal) => {
            let named = |member: &TSSignature| match member {
                TSSignature::TSPropertySignature(it) => {
                    it.key.static_name().and_then(|name| name.as_str().map(str::to_string))
                }
                _ => None,
            };
            listed.extend(literal.members.iter().filter_map(named));
            true
        }
        TSType::TSTypeReference(reference) => {
            let TSTypeName::IdentifierReference(name) = &reference.type_name else {
                return true;
            };
            if generics.iter().any(|generic| generic == name.name.as_str()) {
                return false;
            }
            let arguments = reference.type_arguments.as_ref().map(|list| &list.params);
            match arguments {
                Some(list) if name.name == "Promise" => {
                    list.first().is_some_and(|one| self::written(one, generics, listed))
                }
                _ => true,
            }
        }
        _ => true,
    }
}

impl Returns {
    pub(super) fn of(semantic: &Semantic) -> Returns {
        let mut found: HashMap<u32, Returned> = HashMap::new();
        for node in semantic.nodes().iter() {
            match node.kind() {
                AstKind::ReturnStatement(statement) => {
                    let Some(value) = &statement.argument else { continue };
                    let owner = semantic
                        .nodes()
                        .ancestor_kinds(node.id())
                        .find(|kind| matches!(kind, AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)));
                    if let Some(owner) = owner {
                        found.entry(owner.span().start).or_default().take(value);
                    }
                }
                AstKind::ArrowFunctionExpression(arrow) => {
                    if let Some(value) = arrow.get_expression() {
                        found.entry(arrow.span.start).or_default().take(value);
                    }
                }
                _ => {}
            }
        }
        Returns(found)
    }

    /// The value the function starting at `start` builds, judged by its written type when it has one.
    pub(super) fn built(
        &self,
        start: u32,
        annotation: Option<&TSTypeAnnotation>,
        generics: &[String],
        params: &[Parameter],
    ) -> Option<Built> {
        let returned = self.0.get(&start)?;
        let handed_back = |name: &String| params.iter().any(|param| &param.name == name);
        if !returned.other && returned.names.iter().all(handed_back) {
            return None;
        }
        let mut listed = returned.members.clone();
        let valued = match annotation {
            Some(annotation) => returned.any && written(&annotation.type_annotation, generics, &mut listed),
            None => returned.plain,
        };
        let failure = FAILURES
            .iter()
            .find(|failure| listed.iter().any(|name| name == *failure));
        valued.then(|| Built {
            failure: failure.map(ToString::to_string),
        })
    }
}
