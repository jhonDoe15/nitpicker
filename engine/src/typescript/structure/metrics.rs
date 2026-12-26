//! Per-function and per-class size figures, as `analyzeSource` of the Node analyzer reports them.
use super::callbacks::{self, Signatures};
use super::shape::Shape;
use super::{ClassEntry, FunctionEntry};
use crate::engine::CONTROL_NESTING_LIMIT;
use oxc_ast::AstKind;
use oxc_ast::ast::{Class, ClassElement, ClassType, ExportDefaultDeclarationKind};
use oxc_span::{GetSpan, Span};
use std::collections::HashMap;

fn is_control(kind: AstKind) -> bool {
    matches!(
        kind,
        AstKind::IfStatement(_)
            | AstKind::ForStatement(_)
            | AstKind::ForInStatement(_)
            | AstKind::ForOfStatement(_)
            | AstKind::WhileStatement(_)
            | AstKind::DoWhileStatement(_)
            | AstKind::SwitchStatement(_)
            | AstKind::CatchClause(_)
    )
}

fn is_else_if(shape: &Shape, index: u32) -> bool {
    match (shape.kind(index), shape.parent_kind(index)) {
        (AstKind::IfStatement(inner), Some(AstKind::IfStatement(outer))) => outer
            .alternate
            .as_ref()
            .is_some_and(|alternate| alternate.span() == inner.span),
        _ => false,
    }
}

/// A condition, loop header or switch subject runs before or beside the body, so it opens no level there.
fn is_header(shape: &Shape, parent: u32, child: u32) -> bool {
    let is = |span: Span| shape.tree.is_span(child, span);
    match shape.kind(parent) {
        AstKind::IfStatement(statement) => is(statement.test.span()),
        AstKind::WhileStatement(statement) => is(statement.test.span()),
        AstKind::DoWhileStatement(statement) => is(statement.test.span()),
        AstKind::SwitchStatement(statement) => is(statement.discriminant.span()),
        AstKind::ForOfStatement(statement) => is(statement.right.span()) || is(statement.left.span()),
        AstKind::ForInStatement(statement) => is(statement.right.span()) || is(statement.left.span()),
        AstKind::ForStatement(statement) => {
            statement.init.as_ref().is_some_and(|init| is(init.span()))
                || statement.test.as_ref().is_some_and(|test| is(test.span()))
                || statement.update.as_ref().is_some_and(|update| is(update.span()))
        }
        _ => false,
    }
}

/// What the compiler calls a statement, blocks left out.
fn is_statement(shape: &Shape, index: u32) -> bool {
    match shape.kind(index) {
        AstKind::BreakStatement(_)
        | AstKind::ContinueStatement(_)
        | AstKind::DebuggerStatement(_)
        | AstKind::DoWhileStatement(_)
        | AstKind::EmptyStatement(_)
        | AstKind::ExpressionStatement(_)
        | AstKind::Directive(_)
        | AstKind::ForInStatement(_)
        | AstKind::ForOfStatement(_)
        | AstKind::ForStatement(_)
        | AstKind::IfStatement(_)
        | AstKind::LabeledStatement(_)
        | AstKind::ReturnStatement(_)
        | AstKind::SwitchStatement(_)
        | AstKind::ThrowStatement(_)
        | AstKind::TryStatement(_)
        | AstKind::WhileStatement(_)
        | AstKind::WithStatement(_)
        | AstKind::TSTypeAliasDeclaration(_)
        | AstKind::TSInterfaceDeclaration(_)
        | AstKind::TSEnumDeclaration(_)
        | AstKind::TSNamespaceDeclaration(_)
        | AstKind::TSExternalModuleDeclaration(_)
        | AstKind::TSGlobalDeclaration(_)
        | AstKind::TSImportEqualsDeclaration(_)
        | AstKind::ImportDeclaration(_)
        | AstKind::ExportAllDeclaration(_)
        | AstKind::ExportNamedDeclaration(_)
        | AstKind::ExportFromDeclaration(_)
        | AstKind::TSExportAssignment(_)
        | AstKind::TSNamespaceExportDeclaration(_) => true,
        AstKind::VariableDeclaration(_) => !matches!(
            shape.parent_kind(index),
            Some(AstKind::ForStatement(_) | AstKind::ForInStatement(_) | AstKind::ForOfStatement(_))
        ),
        AstKind::Class(class) => class.r#type == ClassType::ClassDeclaration,
        AstKind::ExportDefaultDeclaration(export) => !matches!(
            export.declaration,
            ExportDefaultDeclarationKind::FunctionDeclaration(_)
                | ExportDefaultDeclarationKind::ClassDeclaration(_)
                | ExportDefaultDeclarationKind::TSInterfaceDeclaration(_)
        ),
        _ => false,
    }
}

/// `own` is the depth of the function's own control statements, `nesting` adds what its list callbacks reach.
struct Body {
    statements: u32,
    own: u32,
    nesting: u32,
}

fn measure(shape: &Shape, index: u32, depth: u32, body: &mut Body) {
    for child in shape.tree.children(index) {
        let at = if is_header(shape, index, child) {
            depth - 1
        } else {
            depth
        };
        if shape.function_like(child) {
            if callbacks::is_list_callback(shape, child) {
                body.nesting = body.nesting.max(joined(shape, child, at));
            }
            continue;
        }
        let inside = if is_control(shape.kind(child)) && !is_else_if(shape, child) {
            at + 1
        } else {
            at
        };
        body.own = body.own.max(inside);
        body.nesting = body.nesting.max(inside);
        body.statements += u32::from(is_statement(shape, child));
        measure(shape, child, inside, body);
    }
}

/// How deep a list callback reaches from where it stands. One whose own statements are over the limit keeps its
/// own finding, so it adds nothing here.
fn joined(shape: &Shape, callback: u32, depth: u32) -> u32 {
    let mut last = callback;
    while let Some(next) = shape.curried_body(last) {
        last = next;
    }
    let body = body_metrics(shape, last);
    if body.own > CONTROL_NESTING_LIMIT || body.nesting == 0 {
        0
    } else {
        depth + 1 + body.nesting
    }
}

/// A list callback inside a function is judged with that function, unless its own statements are over the limit.
fn judged_nesting(shape: &Shape, unit: u32, body: &Body) -> u32 {
    let enclosed = || in_a_body(shape, unit);
    let absorbed = body.own <= CONTROL_NESTING_LIMIT && callbacks::is_list_callback(shape, unit) && enclosed();
    if absorbed { body.own } else { body.nesting }
}

/// Whether the nearest function around the unit reads it with its body. One in a parameter default is read by none.
fn in_a_body(shape: &Shape, unit: u32) -> bool {
    let inner = shape.kind(unit).span();
    std::iter::successors(shape.tree.parent(unit), |at| shape.tree.parent(*at))
        .find(|at| shape.function_like(*at))
        .and_then(|around| shape.body(around))
        .is_some_and(|body| shape.kind(body).span().contains_inclusive(inner))
}

fn body_metrics(shape: &Shape, unit: u32) -> Body {
    let mut body = Body {
        statements: 0,
        own: 0,
        nesting: 0,
    };
    if let Some(root) = shape.body(unit)
        && !shape.function_like(root)
    {
        measure(shape, root, 0, &mut body);
    }
    body
}

/// Stray `;` between class members: the compiler counts each as a member.
fn stray_semicolons(shape: &Shape, class: &Class) -> u32 {
    let text = shape.file.text.as_bytes();
    let mut count = 0;
    let mut at = class.body.span.start as usize + 1;
    let end = class.body.span.end as usize;
    let mut members = class.body.body.iter().peekable();
    loop {
        let (stop, resume, owns) = match members.next() {
            Some(member) => {
                let span = member.span();
                let owns = match member {
                    ClassElement::MethodDefinition(method) => method.value.body.is_none(),
                    ClassElement::StaticBlock(_) => false,
                    _ => true,
                };
                (
                    span.start as usize,
                    span.end as usize,
                    owns && text[span.end as usize - 1] != b';',
                )
            }
            None => (end, end, false),
        };
        count += semicolons(shape, at, stop);
        if resume >= end {
            break;
        }
        at = resume;
        if owns {
            at = shape.with_semicolon(resume as u32) as usize;
        }
    }
    count
}

fn semicolons(shape: &Shape, from: usize, to: usize) -> u32 {
    let bytes = shape.file.text.as_bytes();
    let mut count = 0;
    let mut at = from;
    while at < to {
        match bytes[at] {
            b';' => {
                count += 1;
                at += 1;
            }
            b'/' if bytes.get(at + 1) == Some(&b'/') => {
                while at < to && bytes[at] != b'\n' {
                    at += 1;
                }
            }
            b'/' if bytes.get(at + 1) == Some(&b'*') => {
                at += 2;
                while at + 1 < to && !(bytes[at] == b'*' && bytes[at + 1] == b'/') {
                    at += 1;
                }
                at += 2;
            }
            _ => at += 1,
        }
    }
    count
}

pub fn entries(shape: &Shape, names: &HashMap<u32, String>, display: &str) -> (Vec<FunctionEntry>, Vec<ClassEntry>) {
    let lines = &shape.file.lines;
    let signatures = Signatures::of(shape, display);
    let mut functions = Vec::new();
    let mut classes = Vec::new();
    for index in 0..shape.tree.nodes.len() as u32 {
        if shape.function_like(index) && !shape.curried_inner(index) {
            let mut chain = vec![index];
            while let Some(next) = shape.curried_body(*chain.last().expect("chain")) {
                chain.push(next);
            }
            let body = body_metrics(shape, *chain.last().expect("chain"));
            let start = lines.line(shape.start(index));
            let end = lines.line(shape.end(index));
            let parameters = chain.iter().map(|link| shape.parameters(*link)).max().unwrap_or(0);
            let fixed_by_type = parameters > 0
                && chain
                    .iter()
                    .filter(|link| shape.parameters(**link) == parameters)
                    .all(|link| signatures.fixes(shape, *link));
            functions.push((
                shape.start(index),
                index,
                FunctionEntry {
                    source: display.to_string(),
                    function: names.get(&index).cloned().unwrap_or_default(),
                    start,
                    end,
                    lines: end - start + 1,
                    parameters,
                    fixed_by_type,
                    statements: body.statements,
                    max_control_nesting: judged_nesting(shape, index, &body),
                },
            ));
        }
        if let AstKind::Class(class) = shape.kind(index) {
            let start = lines.line(shape.start(index));
            let end = lines.line(shape.end(index));
            let listed = class.body.body.len() as u32;
            classes.push((
                shape.start(index),
                index,
                ClassEntry {
                    source: display.to_string(),
                    class: class
                        .id
                        .as_ref()
                        .map_or_else(|| "<anonymous>".to_string(), |id| id.name.to_string()),
                    start,
                    end,
                    lines: end - start + 1,
                    members: listed + stray_semicolons(shape, class),
                    methods: class
                        .body
                        .body
                        .iter()
                        .filter(|member| matches!(member, ClassElement::MethodDefinition(_)))
                        .count() as u32,
                },
            ));
        }
    }
    functions.sort_by_key(|(start, index, _)| (*start, *index));
    classes.sort_by_key(|(start, index, _)| (*start, *index));
    (
        functions.into_iter().map(|(_, _, entry)| entry).collect(),
        classes.into_iter().map(|(_, _, entry)| entry).collect(),
    )
}
