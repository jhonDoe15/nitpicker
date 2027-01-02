//! Small SpotBugs detectors, each about one expression, statement or loop: bit masks (`bits`), constant arithmetic
//! (`maths`), locks on shared values (`locks`), regular expressions (`patterns`), a few calls (`reads`), needless objects
//! and type tests (`classes`), and loops and recursion that do not end (`looped`).
mod bits;
mod classes;
mod locks;
mod looped;
mod maths;
mod patterns;
mod reads;
mod value;

use super::Context;
use super::dumb::ranges::known::Known;
use super::idioms::Compiled;
use super::taint::lines::after;
use crate::java::types::expr::unwrap;
use looped::{recursion, spin};
use tree_sitter::Node;

const REST: &[&str] = &[
    maths::PATTERN,
    reads::READ,
    reads::RUN,
    reads::INSTANT,
    classes::STATIC,
    classes::SURE,
    looped::PATTERN,
    recursion::RECURSION,
    recursion::ITSELF,
    spin::PATTERN,
];

/// Those reported once per method, not once per line.
const ONCE: &[&str] = &[reads::READ, reads::RUN];

pub struct Single<'a> {
    pattern: &'static str,
    node: Node<'a>,
    line: usize,
    priority: u8,
    message: String,
    place: String,
    arguments: Vec<String>,
}

/// What a check of one method works with.
pub struct Method<'m, 'a> {
    context: &'m Context<'a>,
    own: &'m str,
    label: &'m str,
    member: Node<'a>,
    nodes: &'m [Node<'a>],
    lambda: bool,
    known: &'m Known<'m, 'a>,
    /// Each store into a local, with its name.
    stores: Vec<(Node<'a>, &'m str)>,
}

impl<'a> Method<'_, 'a> {
    fn after(&self, node: Node) -> usize {
        after(self.context, node)
    }

    /// The line of a call.
    fn called(&self, node: Node) -> usize {
        super::dumb::calls::randoms::call_line(self.context, node)
    }

    /// The method's name as the class file has it.
    fn name(&self) -> Option<&str> {
        if self.lambda {
            return None;
        }
        Some(match self.member.kind() {
            "method_declaration" => self.context.text(self.member.child_by_field_name("name")?),
            _ if self.label.contains(".<static initializer for ") => "<clinit>",
            _ => "<init>",
        })
    }
}

fn side<'a>(node: Node<'a>, name: &str) -> Option<Node<'a>> {
    node.child_by_field_name(name).map(unwrap)
}

pub fn wanted(context: &Context) -> bool {
    [bits::PATTERNS, locks::PATTERNS, patterns::PATTERNS, REST]
        .iter()
        .any(|patterns| context.wants(patterns))
}

fn judged<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Vec<Single<'a>> {
    type Check = for<'m, 'a> fn(&Method<'m, 'a>, Node<'a>) -> Option<Single<'a>>;
    let checks: &[(&[&str], Check)] = &[
        (bits::PATTERNS, bits::check),
        (locks::PATTERNS, locks::check),
        (patterns::PATTERNS, patterns::check),
        (&[maths::PATTERN], maths::check),
        (&[reads::READ], reads::read),
        (&[reads::RUN], reads::run),
        (&[reads::INSTANT], reads::instant),
        (&[classes::STATIC], classes::statics),
        (&[classes::SURE], classes::sure),
        (&[looped::PATTERN], looped::check),
        (&[recursion::RECURSION], recursion::recursion),
        (&[recursion::ITSELF], recursion::itself),
        (&[spin::PATTERN], spin::check),
    ];
    checks
        .iter()
        .filter(|(patterns, _)| method.context.wants(patterns))
        .filter_map(|(_, check)| check(method, node))
        .collect()
}

/// Reports the small patterns in the code of each method, once per line and message or once per method (`ONCE`).
pub fn check<'a>(context: &Context<'a>, own: &str, methods: &[Compiled<'a>], known: &Known<'_, 'a>) {
    for method in methods {
        let work = Method {
            context,
            own,
            label: &method.label,
            member: method.member,
            nodes: &method.nodes,
            lambda: method.lambda,
            known,
            stores: looped::stores(context, &method.nodes),
        };
        let mut kept: Vec<Single> = Vec::new();
        for found in method.nodes.iter().flat_map(|node| judged(&work, *node)) {
            let known = kept.iter().any(|other| {
                other.pattern == found.pattern
                    && other.message == found.message
                    && (ONCE.contains(&found.pattern) || other.line == found.line)
            });
            if !known {
                kept.push(found);
            }
        }
        for found in kept {
            context.report_listed(
                found.pattern,
                found.node,
                found.line,
                found.message,
                found.place,
                found.priority,
                found.arguments,
            );
        }
    }
}
