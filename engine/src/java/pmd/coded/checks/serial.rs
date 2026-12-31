//! Fields of serializable classes whose type cannot be serialized.
use crate::java::pmd::coded::constants::{Const, const_value};
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::hit;
use crate::java::pmd::coded::hit_with;
use crate::java::pmd::coded::message::TypePrinter;
use crate::java::pmd::coded::written::{Declared, declared_text};
use crate::java::types::model::{Type, flag};
use std::collections::{HashMap, HashSet};

const PERSISTENT_NAME: &str = "serialPersistentFields";
const PERSISTENT_TYPE: &str = "java.io.ObjectStreamField[]";
const OWNERS: &[&str] = &["ClassDeclaration", "EnumDeclaration", "RecordDeclaration"];
const TYPE_DECLARATIONS: &[&str] = &[
    "ClassDeclaration",
    "EnumDeclaration",
    "RecordDeclaration",
    "AnnotationTypeDeclaration",
    "AnonymousClassDeclaration",
];

fn fields(ctx: &Ctx, declaration: u32) -> Vec<u32> {
    ctx.descendants(declaration)
        .into_iter()
        .filter(|at| ctx.is(*at, "FieldDeclaration"))
        .collect()
}

fn private_static_final(ctx: &Ctx, field: u32) -> bool {
    ctx.text(field, "Visibility") == "private" && ctx.has_modifier(field, "static") && ctx.has_modifier(field, "final")
}

fn check_persistent_fields(ctx: &Ctx, declaration: u32, out: &mut Vec<Hit>) {
    for field in fields(ctx, declaration) {
        for variable in ctx.declared_variables(field) {
            let name = ctx.text(variable, "Name");
            if name == PERSISTENT_NAME && (!ctx.type_is(variable, PERSISTENT_TYPE) || !private_static_final(ctx, field))
            {
                out.push(Hit {
                    args: vec![name, PERSISTENT_TYPE.to_string()],
                    message: Some("The field ''{0}'' should be private static final with type ''{1}''.".to_string()),
                    ..hit(variable)
                });
            }
        }
    }
}

fn manual_serialization(ctx: &Ctx, declaration: u32) -> bool {
    let (mut write_object, mut read_object, mut write_replace, mut read_resolve) = (false, false, false, false);
    for method in ctx.declarations(declaration, "MethodDeclaration") {
        let name = ctx.text(method, "Name");
        let formals: Vec<u32> = ctx
            .kid(method, "FormalParameters")
            .map_or_default(|list| ctx.kids_named(list, "FormalParameter").collect());
        let first = formals.first().copied();
        let void = ctx.kid(method, "VoidType").is_some();
        let result = ctx.kids(method).iter().copied().find(|kid| {
            !matches!(
                ctx.name(*kid),
                "ModifierList" | "TypeParameters" | "FormalParameters" | "ThrowsList" | "Block"
            )
        });
        let returns_object = result.is_some_and(|result| ctx.type_is_exactly(result, "java.lang.Object"));
        let streams = |kind: &str| formals.len() == 1 && first.is_some_and(|first| ctx.type_is(first, kind)) && void;
        write_object |= name == "writeObject" && streams("java.io.ObjectOutputStream");
        read_object |= name == "readObject" && streams("java.io.ObjectInputStream");
        write_replace |= name == "writeReplace" && formals.is_empty() && returns_object;
        read_resolve |= name == "readResolve" && formals.is_empty() && returns_object;
    }
    write_object && read_object || write_replace && read_resolve
}

fn literals(ctx: &Ctx, owner: u32) -> HashSet<String> {
    ctx.descendants(owner)
        .into_iter()
        .filter(|at| ctx.is(*at, "StringLiteral"))
        .filter_map(|literal| match const_value(ctx, literal) {
            Ok(Some(Const::Text(text))) => Some(text),
            _ => None,
        })
        .collect()
}

fn persistent_fields(ctx: &Ctx, declaration: u32) -> Option<HashSet<String>> {
    let mut found = None;
    for field in fields(ctx, declaration) {
        if !private_static_final(ctx, field) {
            continue;
        }
        for variable in ctx.declared_variables(field) {
            if ctx.type_is(variable, PERSISTENT_TYPE) && ctx.text(variable, "Name") == PERSISTENT_NAME {
                found = ctx.parent(variable);
            }
        }
    }
    let declarator = found?;
    let mut names = literals(ctx, declarator);
    if names.is_empty()
        && let Some(access) = ctx.nth(declarator, 1).filter(|value| ctx.is(*value, "VariableAccess"))
        && let Some(owner) = ctx
            .usages()
            .declaration(access)
            .and_then(|variable| ctx.parent(variable))
    {
        names = literals(ctx, owner);
    }
    Some(names)
}

fn not_serializable(ctx: &Ctx, field: u32, variable: u32, check_abstract: bool) -> bool {
    if ctx
        .declared_type(field)
        .and_then(|written| ctx.symbolic_type(written))
        .is_some_and(|kind| matches!(kind, Type::Variable(_)))
    {
        return check_abstract && !ctx.type_is(variable, "java.io.Serializable");
    }
    let Some(kind) = ctx.type_of(variable) else {
        return false;
    };
    match &kind {
        Type::Primitive(_) | Type::Null => false,
        Type::Variable(_) => check_abstract && !ctx.type_is(variable, "java.io.Serializable"),
        Type::Class(name, _) => {
            let Some(info) = ctx.machine.resolver.index.get(name) else {
                return false;
            };
            let abstract_kind =
                name == crate::java::types::model::OBJECT || info.is_interface || info.flags & flag::ABSTRACT != 0;
            !ctx.type_is(variable, "java.io.Serializable") && (check_abstract || !abstract_kind)
        }
        _ => !ctx.type_is(variable, "java.io.Serializable"),
    }
}

/// The class and the field declaration of a variable that the default serialization of the class writes.
fn serialized_field(ctx: &Ctx, variable: u32) -> Option<(u32, u32)> {
    let declaration = ctx.enclosing(variable, TYPE_DECLARATIONS)?;
    let field = ctx
        .ancestors(variable)
        .nth(1)
        .filter(|at| ctx.is(*at, "FieldDeclaration"))?;
    let is_serialized = ctx.type_is(declaration, "java.io.Serializable")
        && !ctx.type_is(declaration, "java.io.Externalizable")
        && !manual_serialization(ctx, declaration);
    is_serialized.then_some((declaration, field))
}

/// A printer for a field type that cannot be printed as declared: the outer class of an inner class comes from the
/// qualifier, or from the classes around the field when none is written.
fn printer_inside<'a>(ctx: &Ctx<'_, 'a, '_>, declaration: u32, written: Option<u32>) -> TypePrinter<'a> {
    let mut printer = TypePrinter::new(ctx.machine.resolver.index, true);
    let qualifier = written
        .filter(|written| ctx.is(*written, "ClassType"))
        .and_then(|written| ctx.kid(written, "ClassType"));
    if let Some(qualifier) = qualifier {
        if let Some(Type::Class(_, given)) = ctx.symbolic_type(qualifier) {
            printer.outer = given;
        }
        return printer;
    }
    let mut around = Some(declaration);
    while let Some(owner) = around {
        printer.implicit.extend(ctx.class_name(owner));
        around = ctx.enclosing(owner, TYPE_DECLARATIONS).filter(|outer| *outer != owner);
    }
    printer
}

/// The type of a field as PMD prints it with full names.
pub fn shown_type(ctx: &Ctx, declaration: u32, field: u32, variable: u32) -> String {
    let written = ctx.declared_type(field);
    let mut printer = TypePrinter::new(ctx.machine.resolver.index, true);
    let declared = written.and_then(|kind| {
        let declared = Declared {
            holder: field,
            kind,
            variable: Some(variable),
        };
        declared_text(ctx, &mut printer, &declared)
    });
    declared.unwrap_or_else(|| {
        let mut shown = String::new();
        let symbolic = written.and_then(|written| ctx.symbolic_type(written));
        if let Some(kind) = symbolic.or_else(|| ctx.type_of(variable)) {
            printer_inside(ctx, declaration, written).kind(&kind, false, &mut shown);
        }
        shown
    })
}

pub fn non_serializable_class(ctx: &Ctx, out: &mut Vec<Hit>) {
    let check_abstract = ctx.property_flag("checkAbstractTypes", false);
    for owner in ctx.all_of(OWNERS) {
        check_persistent_fields(ctx, owner, out);
    }
    let mut persistent: HashMap<u32, Option<HashSet<String>>> = HashMap::new();
    for &variable in ctx.all("VariableId") {
        let Some((declaration, field)) = serialized_field(ctx, variable) else {
            continue;
        };
        let names = persistent
            .entry(declaration)
            .or_insert_with(|| persistent_fields(ctx, declaration));
        let name = ctx.text(variable, "Name");
        let is_left_out = names.as_ref().is_some_and(|names| !names.contains(&name))
            || ctx.has_modifier(field, "static")
            || ctx.has_modifier(field, "transient");
        if !is_left_out && not_serializable(ctx, field, variable, check_abstract) {
            let owner = ctx.binary_name(declaration).unwrap_or_default();
            let shown = shown_type(ctx, declaration, field, variable);
            out.push(hit_with(variable, &[&name, &owner, &shown]));
        }
    }
}
