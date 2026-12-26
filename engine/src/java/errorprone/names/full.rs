//! UnnecessarilyFullyQualified: a name written in full that an import would make plain.
use super::super::fixes::Fix;
use super::super::{Context, nullness_placement};
use super::chains::{BAD_NESTED, CHAINS, chain_class, dotted, meaning, position, qualified_class};
use super::uses::visits;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{ancestor, parent, walk};
use crate::java::types::model::Type;
use std::collections::HashMap;
use tree_sitter::Node;

const RULE: &str = "UnnecessarilyFullyQualified";

/// Where a qualified name stands in the file, and where its last `.` is, which is where the finding is reported.
#[derive(Clone, Copy)]
struct Span {
    start: usize,
    end: usize,
    dot: usize,
}

/// The declarations an annotation belongs to, and the nodes that end the search for one.
const COPIED_FROM: &[&str] = &[
    "field_declaration",
    "formal_parameter",
    "spread_parameter",
    "method_declaration",
    "constructor_declaration",
    "class_declaration",
    "record_declaration",
    "class_body",
    "lambda_expression",
    "block",
];

struct Use<'t> {
    class: String,
    at: Node<'t>,
    span: Span,
}

/// The names of a file: those written in full by their simple name, in the order they are first met, and the plain ones.
#[derive(Default)]
struct Names<'t> {
    order: Vec<String>,
    full: HashMap<String, Vec<Use<'t>>>,
    /// Each plain name, and whether it is the name of a called method.
    plain: Vec<(Node<'t>, bool)>,
}

impl<'t> Names<'t> {
    fn visit(&mut self, context: &Context, part: Node<'t>) {
        if part.tag() == "spread_parameter" {
            self.add_spread_marks(context, part);
        } else if matches!(part.tag(), "identifier" | "type_identifier") {
            self.add_plain(part);
        } else if CHAINS.contains(&part.tag()) {
            self.add_chain(context, part);
        }
    }

    fn add(&mut self, class: &str, at: Node<'t>, span: Span) {
        let simple = simple_name(class);
        if !self.full.contains_key(simple) {
            self.order.push(simple.to_string());
        }
        let uses = self.full.entry(simple.to_string()).or_default();
        for _ in 0..visits(at) {
            uses.push(Use {
                class: class.to_string(),
                at,
                span,
            });
        }
    }

    /// The annotations before `...` are masked in the parsed text, so they are read from the file's text.
    fn add_spread_marks(&mut self, context: &Context, part: Node<'t>) {
        for mark in nullness_placement::spread_marks(context, part) {
            let (start, end) = mark.name;
            let written = &context.file.text[start..end];
            let name: String = written.chars().filter(|letter| !letter.is_whitespace()).collect();
            let Some(dot) = written.rfind('.') else { continue };
            if BAD_NESTED.contains(&simple_name(&name)) || context.suppressed(RULE, part) {
                continue;
            }
            if let Some(class) = qualified_class(context, part, &name) {
                let dot = start + dot;
                self.add(&class, part, Span { start, end, dot });
            }
        }
    }

    fn add_plain(&mut self, part: Node<'t>) {
        let holder = parent(part);
        if holder.is_some_and(|holder| CHAINS.contains(&holder.kind()) && holder.named_child(0) != Some(part)) {
            return;
        }
        let is_called = holder.is_some_and(|holder| {
            holder.kind() == "method_invocation" && holder.child_by_field_name("name") == Some(part)
        });
        self.plain.push((part, is_called));
    }

    fn add_chain(&mut self, context: &Context, part: Node<'t>) {
        let is_qualifier = |holder: Node| holder.named_child(0) == Some(part) && chain_class(context, holder).is_some();
        if ancestor(part, &["import_declaration", "package_declaration"]).is_some()
            || parent(part).is_some_and(is_qualifier)
        {
            return;
        }
        let Some(at) = importable(context, part) else { return };
        let Some(class) = chain_class(context, at) else { return };
        if !context.suppressed(RULE, at) {
            let (start, end) = (at.start_byte(), at.end_byte());
            let dot = position(at);
            self.add(&class, at, Span { start, end, dot });
        }
    }

    /// Whether a plain use of the simple name means something else than the class.
    fn clashes(&self, context: &Context, simple: &str, class: &str) -> bool {
        let resolver = context.resolver;
        let is_other = |name: Node| match name.kind() {
            "type_identifier" => resolver.class_name(name, simple).as_deref() != Some(class),
            _ if resolver.is_variable(name, simple) => {
                !matches!(resolver.type_of(name), Some(Type::Class(name, _)) if name == class)
            }
            _ => resolver.class_name(name, simple).is_some_and(|name| name != class),
        };
        self.plain
            .iter()
            .filter(|(name, _)| context.text(*name) == simple)
            .any(|(name, is_called)| *is_called || is_other(*name))
    }

    fn message_and_fix(&self, context: &Context, simple: &str) -> Option<(String, Fix)> {
        let uses = &self.full[simple];
        let class = &uses[0].class;
        if uses.iter().any(|other| other.class != *class)
            || simple.starts_with(|first: char| first.is_ascii_lowercase())
            || simple == "Annotation"
            || self.clashes(context, simple, class)
        {
            return None;
        }
        let meanings: Vec<Option<String>> = uses.iter().map(|one| meaning(context, one.at, simple)).collect();
        if meanings.iter().flatten().any(|name| name != class) {
            return None;
        }
        let message = format!(
            "The fully qualified name '{class}' is unambiguous to the compiler if imported, prefer using the name '{simple}'."
        );
        let spans = uses.iter().map(|one| one.span);
        let fix = spans.fold(Fix::new(), |fix, span| fix.and(span.start, span.end, simple));
        let fix = if meanings.contains(&None) {
            fix.with_imports()
        } else {
            fix
        };
        Some((message, fix))
    }
}

fn simple_name(class: &str) -> &str {
    class.rsplit('.').next().unwrap_or_default()
}

/// The part of a chain to import: a nested class with a name that says little alone, such as `Builder`, keeps the
/// class around it.
fn importable<'t>(context: &Context, chain: Node<'t>) -> Option<Node<'t>> {
    let mut at = chain;
    loop {
        let text = dotted(context, at)?;
        let is_vague = BAD_NESTED.contains(&simple_name(&text));
        if !is_vague || at.kind() != "field_access" && chain_class(context, at).is_none() {
            return Some(at);
        }
        at = at.named_child(0).filter(|inner| CHAINS.contains(&inner.kind()))?;
    }
}

pub fn unnecessarily_fully_qualified(context: &Context, node: Node) {
    if node.tag() != "program" || context.file.path.ends_with("package-info.java") {
        return;
    }
    let mut names = Names::default();
    walk(node, |part| names.visit(context, part));
    let mut reported = Vec::new();
    for simple in &names.order {
        if let Some((message, fix)) = names.message_and_fix(context, simple) {
            reported.push((&names.full[simple], message, [fix]));
        }
    }
    let mut places = reported.iter().flat_map(|(uses, ..)| uses.iter().map(|one| one.at));
    if let Some(at) = places.find(|at| copied_by_lombok(context, *at)) {
        context.hand_back(RULE, at);
        return;
    }
    for (uses, message, fix) in &reported {
        for one in *uses {
            context.report_fixed(RULE, one.at, one.span.dot, message, fix);
        }
    }
}

/// A name inside an annotation that a Lombok sharing its copies may copy onto what it writes: on a field, a record
/// component, a parameter of a method or constructor that Lombok reads (`@Builder`), or on a `@Jacksonized` class,
/// and not one of Lombok's own except `@NonNull` (written in full or imported by name: a name under `import lombok.*`
/// may be any class). Error Prone reads such a name at the position of the last member
/// written with it, so the file goes to Error Prone.
fn copied_by_lombok(context: &Context, at: Node) -> bool {
    if !context.resolver.index.lombok_shares_annotations {
        return false;
    }
    let Some(annotation) = ancestor(at, &["marker_annotation", "annotation"]) else {
        return false;
    };
    let written = annotation
        .child_by_field_name("name")
        .map_or("", |name| context.text(name));
    let own = written.starts_with("lombok.")
        || context
            .resolver
            .scope
            .single
            .get(written)
            .is_some_and(|imported| imported.starts_with("lombok."));
    if own && !context.resolver.lombok_name(written, "NonNull") {
        return false;
    }
    ancestor(annotation, COPIED_FROM).is_some_and(|declaration| match declaration.kind() {
        "field_declaration" => true,
        "formal_parameter" | "spread_parameter" => parent(declaration)
            .and_then(parent)
            .is_some_and(|holder| passes_annotations(context, holder)),
        "class_declaration" | "record_declaration" => context
            .resolver
            .annotation_names(declaration)
            .iter()
            .any(|name| name == "lombok.extern.jackson.Jacksonized"),
        _ => false,
    })
}

/// Whether Lombok copies the annotations of these parameters: those of a record, or of what it builds.
fn passes_annotations(context: &Context, holder: Node) -> bool {
    let resolver = context.resolver;
    match holder.kind() {
        "record_declaration" => true,
        "method_declaration" | "constructor_declaration" => resolver
            .annotation_names(holder)
            .iter()
            .any(|name| resolver.lombok_name(name, "Builder")),
        _ => false,
    }
}
