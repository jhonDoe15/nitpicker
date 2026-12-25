//! Whether a function builds a value of its own for its callers (#5046): not nothing, not `this`, not what a type
//! parameter or a call it forwards stands for, not a function (#5844).
mod functions;

use crate::context::calls::{Built, Parameter};
use oxc_ast::AstKind;
use oxc_ast::ast::TSTypeParameterDeclaration;
use oxc_ast::ast::{Expression, ObjectPropertyKind, TSSignature, TSType, TSTypeAnnotation, TSTypeName};
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use std::collections::{HashMap, HashSet};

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
    /// The fields of each object written out, and whether a returned value is anything else.
    objects: Vec<Vec<String>>,
    unlisted: bool,
    /// Whether a function is returned, and whether a value that is not plainly one is.
    function: bool,
    other_than_function: bool,
}

/// What each function of a file returns, by the offset the function starts at.
pub(super) struct Returns {
    by_start: HashMap<u32, Returned>,
    types: HashMap<String, Written>,
}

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
        Expression::UnaryExpression(it) => !it.operator.is_void() && !it.operator.is_delete(),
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

/// The fields of an object written out; none when a spread or a computed name adds others.
fn keys(value: &Expression) -> Option<Vec<String>> {
    let Expression::ObjectExpression(object) = value.get_inner_expression() else {
        return None;
    };
    let listed = members(value);
    (listed.len() == object.properties.len()).then_some(listed)
}

impl Returned {
    /// The fields every returned object has.
    fn keys(&self) -> Option<Vec<String>> {
        let first = self.objects.first()?;
        let same = |other: &Vec<String>| other.len() == first.len() && other.iter().all(|key| first.contains(key));
        (!self.unlisted && self.objects.iter().all(same)).then(|| first.clone())
    }

    /// Takes one returned value; `own` holds the objects with a method that reads the object itself.
    fn take(&mut self, semantic: &Semantic, value: &Expression, own: &HashSet<u32>) {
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
        if !nothing && !matches!(inner, Expression::NullLiteral(_)) {
            let callable = functions::is_function(semantic, value);
            self.function |= callable;
            self.other_than_function |= !callable;
        }
        self.members.extend(members(value));
        match keys(value).filter(|_| !own.contains(&inner.span().start)) {
            Some(keys) => self.objects.push(keys),
            None => self.unlisted |= !nothing && !matches!(inner, Expression::NullLiteral(_)),
        }
    }
}

/// What a written type says the function builds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Written {
    Value,
    Nothing,
    /// A name declared elsewhere, which may stand for `void`: the returned values must show one.
    Elsewhere,
}

/// Names the language gives that are always a value.
const BUILT_IN: &[&str] = &[
    "Array",
    "ReadonlyArray",
    "Record",
    "Map",
    "Set",
    "Partial",
    "Readonly",
    "Date",
];

fn written(kind: &TSType, generics: &[String], known: &HashMap<String, Written>, listed: &mut Vec<String>) -> Written {
    match kind {
        TSType::TSVoidKeyword(_) | TSType::TSNeverKeyword(_) | TSType::TSUndefinedKeyword(_) => Written::Nothing,
        TSType::TSAnyKeyword(_) | TSType::TSUnknownKeyword(_) | TSType::TSNullKeyword(_) => Written::Nothing,
        TSType::TSThisType(_) | TSType::TSTypePredicate(_) => Written::Nothing,
        TSType::TSUnionType(union) => {
            let each: Vec<Written> = union
                .types
                .iter()
                .map(|one| written(one, generics, known, listed))
                .collect();
            let first = [Written::Value, Written::Elsewhere]
                .into_iter()
                .find(|wanted| each.contains(wanted));
            first.unwrap_or(Written::Nothing)
        }
        TSType::TSTypeLiteral(literal) => {
            let named = |member: &TSSignature| match member {
                TSSignature::TSPropertySignature(it) => {
                    it.key.static_name().and_then(|name| name.as_str().map(str::to_string))
                }
                _ => None,
            };
            listed.extend(literal.members.iter().filter_map(named));
            Written::Value
        }
        TSType::TSTypeReference(reference) => {
            let TSTypeName::IdentifierReference(name) = &reference.type_name else {
                return Written::Elsewhere;
            };
            let name = name.name.as_str();
            if generics.iter().any(|generic| generic == name) {
                return Written::Nothing;
            }
            if let Some(local) = known.get(name) {
                return *local;
            }
            let first = reference.type_arguments.as_ref().and_then(|list| list.params.first());
            match first {
                Some(one) if name == "Promise" || name == "PromiseLike" => written(one, generics, known, listed),
                _ if BUILT_IN.contains(&name) => Written::Value,
                _ => Written::Elsewhere,
            }
        }
        _ => Written::Value,
    }
}

/// The types the file declares itself, so that an alias of `void` is read as `void`.
fn declared_types(semantic: &Semantic) -> HashMap<String, Written> {
    let mut known = HashMap::new();
    for node in semantic.nodes().iter() {
        match node.kind() {
            AstKind::TSInterfaceDeclaration(it) => {
                known.insert(it.id.name.to_string(), Written::Value);
            }
            AstKind::TSTypeAliasDeclaration(it) => {
                let kind = written(&it.type_annotation, &[], &HashMap::new(), &mut Vec::new());
                known.insert(it.id.name.to_string(), kind);
            }
            _ => {}
        }
    }
    known
}

/// The offsets of the objects with a method or getter that reads its own object through `this`.
fn reading_themselves(semantic: &Semantic) -> HashSet<u32> {
    let nodes = semantic.nodes();
    let readers = nodes
        .iter()
        .filter(|node| matches!(node.kind(), AstKind::ThisExpression(_)));
    let objects = readers.filter_map(|node| {
        let method = nodes
            .ancestor_ids(node.id())
            .find(|id| matches!(nodes.kind(*id), AstKind::Function(_)))?;
        let object = nodes.ancestor_kinds(method).nth(1)?;
        matches!(object, AstKind::ObjectExpression(_)).then(|| object.span().start)
    });
    objects.collect()
}

impl Returns {
    pub(super) fn of(semantic: &Semantic) -> Returns {
        let own = reading_themselves(semantic);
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
                        found.entry(owner.span().start).or_default().take(semantic, value, &own);
                    }
                }
                AstKind::ArrowFunctionExpression(arrow) => {
                    if let Some(value) = arrow.get_expression() {
                        found.entry(arrow.span.start).or_default().take(semantic, value, &own);
                    }
                }
                _ => {}
            }
        }
        Returns {
            by_start: found,
            types: declared_types(semantic),
        }
    }

    /// The value the function starting at `start` builds, judged by its written type when it has one.
    pub(super) fn built(
        &self,
        start: u32,
        annotation: Option<&TSTypeAnnotation>,
        generics: &[String],
        params: &[Parameter],
    ) -> Option<Built> {
        let returned = self.by_start.get(&start)?;
        let handed_back = |name: &String| params.iter().any(|param| &param.name == name);
        if !returned.other && returned.names.iter().all(handed_back) {
            return None;
        }
        let hands_function = returned.function && !returned.other_than_function;
        if hands_function || annotation.is_some_and(|one| functions::is_function_type(&one.type_annotation)) {
            return None;
        }
        let mut listed = returned.members.clone();
        let valued = match annotation {
            Some(annotation) => match written(&annotation.type_annotation, generics, &self.types, &mut listed) {
                Written::Value => returned.any,
                Written::Elsewhere => returned.plain,
                Written::Nothing => false,
            },
            None => returned.plain,
        };
        let failure = FAILURES
            .iter()
            .find(|failure| listed.iter().any(|name| name == *failure));
        let chained = listed.iter().any(|name| name == "then" || name == "catch");
        (valued && !chained).then(|| Built {
            failure: failure.map(ToString::to_string),
            keys: annotation.map_or_else(|| returned.keys(), |_| None),
        })
    }
}
