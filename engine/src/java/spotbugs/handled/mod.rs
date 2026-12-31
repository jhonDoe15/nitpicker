//! FindSecBugs' detectors of what a handler is given and hands out, each measured on test code. `calls` holds the two
//! file name detectors, the Freemarker and Velocity template ones, the JSP include and the expression view one;
//! `permissions` the two file permission ones; `redirect` the unvalidated Spring redirect; `entities` the entity
//! detector; `serial` the deserialization gadget; and `validation` the text changed after it was validated.
mod calls;
mod constants;
mod entities;
mod permissions;
mod redirect;
mod serial;
mod validation;

use super::Context;
use super::idioms::{Compiled, compiled};
use tree_sitter::Node;

const MAPPINGS: &[&str] = &[
    "org.springframework.web.bind.annotation.RequestMapping",
    "org.springframework.web.bind.annotation.GetMapping",
    "org.springframework.web.bind.annotation.PostMapping",
    "org.springframework.web.bind.annotation.PutMapping",
    "org.springframework.web.bind.annotation.DeleteMapping",
    "org.springframework.web.bind.annotation.PatchMapping",
];

/// One finding of a method. FindSecBugs gives one for each pattern, line and message of a method.
struct Found<'a> {
    pattern: &'static str,
    at: Node<'a>,
    line: usize,
    message: String,
}

impl<'a> Found<'a> {
    fn new(pattern: &'static str, at: Node<'a>, line: usize, message: impl Into<String>) -> Self {
        let message = message.into();
        Self {
            pattern,
            at,
            line,
            message,
        }
    }

    fn same(&self, other: &Found) -> bool {
        (self.pattern, self.line, &self.message) == (other.pattern, other.line, &other.message)
    }
}

fn mapped(context: &Context, method: Node) -> bool {
    method.kind() == "method_declaration"
        && context
            .resolver
            .annotation_names(method)
            .iter()
            .any(|written| MAPPINGS.iter().any(|name| named(written, name)))
}

/// Whether an annotation is the listed one; a name the run cannot resolve is matched by its simple name.
fn named(written: &str, listed: &str) -> bool {
    written == listed || (!written.contains('.') && listed.rsplit('.').next() == Some(written))
}

fn report(context: &Context, method: &Compiled, found: Vec<Found>) {
    for (at, one) in found.iter().enumerate() {
        if found[..at].iter().any(|earlier| earlier.same(one)) {
            continue;
        }
        let priority = match one.pattern {
            calls::INCLUDE => 1,
            calls::FILENAMEUTILS | validation::PATTERN => 3,
            _ => 2,
        };
        let place = super::place::function(&method.label);
        context.report_listed(
            one.pattern,
            one.at,
            one.line,
            one.message.clone(),
            place,
            priority,
            Vec::new(),
        );
    }
}

pub fn handled<'a>(context: &Context<'a>, declared: &[Node<'a>]) {
    let patterns: Vec<&str> = [
        calls::PATTERNS,
        redirect::PATTERNS,
        entities::PATTERNS,
        permissions::PATTERNS,
        &[serial::PATTERN, validation::PATTERN],
    ]
    .concat();
    let marks = [
        calls::MARKS,
        redirect::MARKS,
        entities::MARKS,
        permissions::MARKS,
        serial::MARKS,
        validation::MARKS,
    ]
    .concat();
    if !context.wants(&patterns) || !marks.iter().any(|mark| context.file.text.contains(*mark)) {
        return;
    }
    for class in declared.iter().copied() {
        let Some(own) = context.resolver.scope.names.get(&class.id()).cloned() else {
            continue;
        };
        let methods = compiled(context, &own, class);
        let handler = methods.iter().any(|method| mapped(context, method.member));
        serial::check(context, &own, class);
        let mut implicit = Vec::new();
        calls::unwritten(context, class, &mut implicit);
        if let Some(first) = implicit.first() {
            let constructor = Compiled {
                label: format!("{}.<init>()", super::names::binary(context, &own)),
                member: first.at,
                nodes: Vec::new(),
                lambda: false,
            };
            report(context, &constructor, implicit);
        }
        for method in &methods {
            let mut found = Vec::new();
            calls::check(context, &own, class, method, &mut found);
            permissions::check(context, method, &mut found);
            if handler {
                redirect::check(context, method, &mut found);
            }
            entities::check(context, method, &mut found);
            validation::check(context, &own, method, &mut found);
            report(context, method, found);
        }
    }
}
