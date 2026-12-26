use crate::typescript::resolve::Modules;
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, Expression};
use oxc_span::{GetSpan, Span};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static HANDLERS: OnceLock<HashSet<PathBuf>> = OnceLock::new();

fn option<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|argument| argument == name)
        .and_then(|at| args.get(at + 1))
        .map(String::as_str)
}

fn imported(line: &str) -> Option<&str> {
    let from = line.split_once("require(").or_else(|| line.split_once(" from "))?.1;
    let quoted = from.trim_start_matches(' ');
    let quote = quoted.chars().next().filter(|quote| matches!(quote, '\'' | '"'))?;
    quoted[1..].split(quote).next().filter(|source| source.starts_with('.'))
}

fn found(project: &Path, list: &str) -> HashSet<PathBuf> {
    let mut handlers = HashSet::new();
    for relative in list.lines() {
        let file = project.join(relative);
        let Ok(text) = crate::engine::encoding::read_typescript(&file) else {
            continue;
        };
        if !text.contains("multer") {
            continue;
        }
        let sources = text.lines().filter_map(imported);
        handlers.extend(sources.filter_map(|source| Modules::shared().followed(source, &file)));
    }
    handlers
}

pub fn scan(args: &[String]) {
    let (Some(project), Some(files)) = (option(args, "--project"), option(args, "--files")) else {
        return;
    };
    let Ok(list) = crate::engine::encoding::read_typescript(files) else {
        return;
    };
    let _ = HANDLERS.set(found(Path::new(project), &list));
}

fn takes_files(text: &str) -> bool {
    let signs = [".single(", ".array(", ".fields(", ".none()", ".any()"];
    !text.contains("=>") && signs.iter().any(|sign| text.contains(sign))
}

fn is_middleware(nodes: &Nodes, argument: &Argument) -> bool {
    let listed = match argument {
        Argument::ArrayExpression(array) => array
            .elements
            .iter()
            .filter_map(|element| element.as_expression())
            .collect(),
        other => other.as_expression().into_iter().collect::<Vec<_>>(),
    };
    let declared = listed.iter().any(|each| {
        let Expression::Identifier(name) = each else {
            return false;
        };
        let declarator = nodes.symbol(name).and_then(|symbol| nodes.declarator(symbol));
        declarator.is_some_and(|found| takes_files(nodes.text(found.span)))
    });
    declared || takes_files(nodes.text(argument.span()))
}

fn named(nodes: &Nodes, argument: &Argument) -> Option<Span> {
    let Argument::Identifier(name) = argument else {
        return None;
    };
    let symbol = nodes.symbol(name)?;
    let declared = nodes.semantic.scoping().symbol_declaration(symbol);
    Some(nodes.semantic.nodes().kind(declared).span())
}

fn reads_a_file(nodes: &Nodes, span: Span) -> bool {
    let text = nodes.text(span);
    ["req.file", "request.file"].iter().any(|sign| text.contains(sign))
}

pub fn spans(nodes: &Nodes) -> Vec<Span> {
    let mut found = Vec::new();
    for node in nodes.semantic.nodes().iter() {
        match node.kind() {
            AstKind::CallExpression(call) if call.arguments.iter().any(|each| is_middleware(nodes, each)) => {
                let everywhere = nodes.text(call.callee.span()).ends_with(".use");
                found.push(if everywhere { Span::new(0, u32::MAX) } else { call.span });
                found.extend(call.arguments.iter().filter_map(|argument| named(nodes, argument)));
            }
            AstKind::Function(function) if reads_a_file(nodes, function.span) => found.push(function.span),
            AstKind::ArrowFunctionExpression(arrow) if reads_a_file(nodes, arrow.span) => found.push(arrow.span),
            _ => {}
        }
    }
    found
}

pub fn handles(file: &str) -> bool {
    HANDLERS
        .get()
        .is_some_and(|handlers| handlers.contains(Path::new(file)))
}
