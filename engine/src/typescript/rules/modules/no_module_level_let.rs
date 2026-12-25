//! `no-module-level-let`: a `let` declared at the top of the module, exported or not, is hidden mutable module state.
use crate::typescript::rules::Context;
use oxc_ast::ast::{Declaration, Statement, VariableDeclarationKind};
use oxc_span::Span;

const RULE: &str = "no-module-level-let";
const MESSAGE: &str = "Use 'const' instead of module-level 'let'. Keep state in a parameter or in an object constructed in the composition root and passed in.";

pub fn check(context: &mut Context) {
    let mut spans: Vec<Span> = Vec::new();
    for statement in &context.file.program.body {
        match statement {
            Statement::VariableDeclaration(declaration) if declaration.kind == VariableDeclarationKind::Let => {
                spans.push(declaration.span)
            }
            Statement::ExportDeclaration(export) => {
                if let Declaration::VariableDeclaration(declaration) = &export.declaration {
                    if declaration.kind == VariableDeclarationKind::Let {
                        spans.push(declaration.span);
                    }
                }
            }
            _ => {}
        }
    }
    for span in spans {
        context.report_range(RULE, span.start, Some(span.end), MESSAGE.to_string());
    }
}
