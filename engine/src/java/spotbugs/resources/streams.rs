//! FindOpenStream: a stream or a database resource that a way out of the method (a `return` or the end) leaves open.
//! OS_OPEN_STREAM and ODR_OPEN_DATABASE_RESOURCE, priority 2, once per site, on the line SpotBugs gives: a call's
//! name, and for a `new` the first line of its statement. Their `_EXCEPTION_PATH` variants are priority 3, which a
//! `-medium` run never shows, so the engine does not report them. Measured on SpotBugs 4.9.8:
//! - a site is a `new` of any subtype of `InputStream`, `OutputStream`, `Reader`, `Writer` or `ZipFile` (anonymous
//!   and user classes too) except the in-memory ones (`ByteArray*`, `CharArray*`, `String*`), and the calls
//!   `Files.newInputStream`, `newOutputStream`, `newBufferedReader`, `newBufferedWriter` and
//!   `Class.getResourceAsStream` (not a `ClassLoader`'s, not `URL.openStream`, not a socket's or process's stream);
//! - a `new` of a stream with a stream among its arguments is a wrapper, not a site: it stands for what it wraps,
//!   on one line or on several, and a site is the innermost `new` or call (`new BufferedReader(new FileReader(f))`
//!   is one site, a wrapper over a parameter or a field none, a wrapper over an in-memory stream none);
//! - one finding per method and type (a `new`'s base class, a call's return type, `Connection`, `Statement`,
//!   `PreparedStatement`), at the first site in the source, the others being "another instance";
//! - a stream and its wrappers are one finding, at the last wrapper (the line of its statement); a wrapper over a
//!   stream that was closed opens it again;
//! - a site is closed by `close()` on it or on a wrapper of it, left alone when it is returned, stored in a field or
//!   an array, passed to any method or constructor (a wrapper constructor excepted), captured by a lambda, or named
//!   in a try-with-resources (declared there, or `try (in)`), and where its variable is tested against `null` the
//!   null side holds none;
//! - `DriverManager.getConnection` and a `DataSource`'s are a `Connection` site; `createStatement()` on a
//!   connection is a `Statement` site, and `prepareStatement` and `prepareCall` a `PreparedStatement` one, unless
//!   the connection is a parameter of the method (a field, a call result or a local all count; closing the
//!   connection does not close its statements). A `ResultSet` is none;
//! - a site is reported when a path without exception edges leaves the method holding it: a path ending in a
//!   `throw` or in an endless loop does not count, nor does one that only closes after an exception.
use super::super::{Context, names, place};
use super::flow::{Event, Keys, NULL, Resource, leaks};
use crate::engine::source::{ancestor, named_children, parent, walk};
use crate::java::flow::cfg::{self, unwrap};
use std::collections::BTreeMap;
use tree_sitter::Node;

pub const PATTERNS: &[&str] = &[
    "OS_OPEN_STREAM",
    "OS_OPEN_STREAM_EXCEPTION_PATH",
    "ODR_OPEN_DATABASE_RESOURCE",
    "ODR_OPEN_DATABASE_RESOURCE_EXCEPTION_PATH",
];
const STREAMS: &[&str] = &["java.io.InputStream", "java.io.OutputStream", "java.io.Reader", "java.io.Writer", "java.util.zip.ZipFile"];
const IN_MEMORY: &[&str] = &[
    "java.io.ByteArrayInputStream",
    "java.io.ByteArrayOutputStream",
    "java.io.CharArrayReader",
    "java.io.CharArrayWriter",
    "java.io.StringReader",
    "java.io.StringWriter",
    "java.io.StringBufferInputStream",
];
const FILES: &[&str] = &["newInputStream", "newOutputStream", "newBufferedReader", "newBufferedWriter"];
const CONNECTION: &str = "java.sql.Connection";
const DATA_SOURCE: &str = "javax.sql.DataSource";
const STATEMENTS: &[&str] = &["createStatement", "prepareStatement", "prepareCall"];

/// What a site is, as SpotBugs' message names it.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Stream,
    Connection,
    Statement,
    Prepared,
}

impl Kind {
    fn pattern(self) -> &'static str {
        if self == Kind::Stream { PATTERNS[0] } else { PATTERNS[2] }
    }
    fn message(self, label: &str) -> String {
        let what = match self {
            Kind::Stream => "stream",
            Kind::Connection => "Connection",
            Kind::Statement => "Statement",
            Kind::Prepared => "PreparedStatement",
        };
        format!("{label} may fail to close {what}")
    }
}

/// Where a value comes from: a new resource, a wrapper of the value an expression holds, or nothing tracked.
enum Origin<'t> {
    Fresh(Kind),
    Wraps(Node<'t>),
    Not,
}

struct Streams;

fn is_a(context: &Context, name: &str, of: &[&str]) -> bool {
    of.iter().any(|target| name == *target || context.resolver.index.is_subtype(name, target))
}

fn is_stream(context: &Context, node: Node) -> bool {
    context.resolver.type_of(node).is_some_and(|kind| is_a(context, &kind.erased().name(), STREAMS))
}

/// The stream arguments of a `new` are the first of its arguments of a stream type.
fn stream_argument<'t>(context: &Context, creation: Node<'t>) -> Option<Node<'t>> {
    let arguments = creation.child_by_field_name("arguments")?;
    named_children(arguments).into_iter().find(|argument| is_stream(context, *argument))
}

fn origin<'t>(context: &Context, node: Node<'t>) -> Origin<'t> {
    let node = unwrap(node);
    match node.kind() {
        "object_creation_expression" => {
            let Some(kind) = context.resolver.type_of(node) else { return Origin::Not };
            let name = kind.erased().name();
            if !is_a(context, &name, STREAMS) {
                return Origin::Not;
            }
            match stream_argument(context, node) {
                Some(inner) => match origin(context, inner) {
                    Origin::Not if matches!(unwrap(inner).kind(), "object_creation_expression" | "method_invocation") => Origin::Not,
                    Origin::Not => Origin::Wraps(inner),
                    found => found,
                },
                None if is_a(context, &name, IN_MEMORY) => Origin::Not,
                None => Origin::Fresh(Kind::Stream),
            }
        }
        "method_invocation" => call(context, node).map_or(Origin::Not, Origin::Fresh),
        _ => Origin::Not,
    }
}

/// The kind of resource a call opens.
fn call(context: &Context, node: Node) -> Option<Kind> {
    let name = context.text(node.child_by_field_name("name")?);
    if !matches!(name, "newInputStream" | "newOutputStream" | "newBufferedReader" | "newBufferedWriter" | "getResourceAsStream" | "getConnection")
        && !STATEMENTS.contains(&name)
    {
        return None;
    }
    let resolved = context.resolver.resolve_call(node)?;
    let declaring = resolved.declaring.as_str();
    let is = |of: &str| declaring == of || context.resolver.index.is_subtype(declaring, of);
    match name {
        _ if FILES.contains(&name) && declaring == "java.nio.file.Files" => Some(Kind::Stream),
        "getResourceAsStream" if declaring == "java.lang.Class" => Some(Kind::Stream),
        "getConnection" if declaring == "java.sql.DriverManager" || is(DATA_SOURCE) => Some(Kind::Connection),
        _ if STATEMENTS.contains(&name) && is(CONNECTION) => {
            let object = unwrap(node.child_by_field_name("object")?);
            if object.kind() == "identifier" && is_parameter(context, object) {
                return None;
            }
            Some(if name == "createStatement" { Kind::Statement } else { Kind::Prepared })
        }
        _ => None,
    }
}

/// The names a method, constructor or lambda declares as parameters.
fn parameter_names<'t>(declaration: Node<'t>) -> Vec<Node<'t>> {
    let Some(parameters) = declaration.child_by_field_name("parameters") else { return Vec::new() };
    if parameters.kind() == "identifier" {
        return vec![parameters];
    }
    named_children(parameters)
        .into_iter()
        .filter_map(|part| match part.kind() {
            "identifier" => Some(part),
            "formal_parameter" => part.child_by_field_name("name"),
            "spread_parameter" => named_children(part).into_iter().find(|inner| inner.kind() == "variable_declarator").and_then(|inner| inner.child_by_field_name("name")),
            _ => None,
        })
        .collect()
}

/// Whether a name is a parameter of the method or lambda around it.
fn is_parameter(context: &Context, name: Node) -> bool {
    let wanted = context.text(name);
    let mut here = parent(name);
    while let Some(node) = here {
        if matches!(node.kind(), "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" | "lambda_expression")
            && parameter_names(node).into_iter().any(|declared| context.text(declared) == wanted)
        {
            return true;
        }
        here = parent(node);
    }
    false
}

/// A local variable that is not a parameter: only it can hold a stream this method opened.
fn tracked_local(context: &Context, node: Node) -> bool {
    let node = unwrap(node);
    node.kind() == "identifier"
        && matches!(context.resolver.binding(node, context.text(node)), Some(crate::java::types::expr::Binding::Local(_)))
        && !is_parameter(context, node)
}

/// A `new` or call that is the stream a wrapper around it wraps, or a try-with-resources resource: it is no site.
fn inner(context: &Context, node: Node) -> bool {
    let mut up = parent(node);
    while let Some(holder) = up.filter(|holder| holder.kind() == "parenthesized_expression") {
        up = parent(holder);
    }
    let Some(holder) = up else { return false };
    match holder.kind() {
        "resource" => true,
        "argument_list" => parent(holder)
            .filter(|creation| creation.kind() == "object_creation_expression")
            .is_some_and(|creation| context.resolver.type_of(creation).is_some_and(|kind| is_a(context, &kind.erased().name(), STREAMS)) && is_stream(context, node)),
        _ => false,
    }
}

/// The identifiers a lambda or anonymous class names that are locals of the method around it.
fn captured<'t>(context: &Context, body: Node<'t>) -> Vec<Node<'t>> {
    let mut names = Vec::new();
    walk(body, |part| {
        let local = part.kind() == "identifier"
            && matches!(context.resolver.binding(part, context.text(part)), Some(crate::java::types::expr::Binding::Local(_)));
        if local {
            names.push(part);
        }
    });
    names
}

impl Streams {
    fn key(&self, context: &Context, keys: &Keys, node: Node) -> String {
        let node = unwrap(node);
        self.value(context, node, keys).unwrap_or_else(|| keys.of(context, node))
    }
    fn arguments<'t>(step: Node<'t>) -> Vec<Node<'t>> {
        let arguments = step.child_by_field_name("arguments");
        arguments.map(named_children).unwrap_or_default().into_iter().filter(|argument| !argument.kind().ends_with("comment")).collect()
    }
}

impl Resource for Streams {
    fn event(&self, context: &Context, step: Node, keys: &Keys) -> Option<Event> {
        match step.kind() {
            "object_creation_expression" | "method_invocation" => {
                if step.kind() == "method_invocation" && step.child_by_field_name("arguments").is_some_and(|arguments| arguments.named_child_count() == 0) {
                    let closes = step.child_by_field_name("name").is_some_and(|name| context.text(name) == "close");
                    if let Some(object) = step.child_by_field_name("object").filter(|_| closes) {
                        return Some(Event::Close(self.key(context, keys, object)));
                    }
                }
                match origin(context, step) {
                    Origin::Fresh(_) if inner(context, step) => None,
                    Origin::Fresh(_) => Some(Event::Open(format!("value@{}", step.id()))),
                    Origin::Wraps(_) if inner(context, step) => None,
                    // A wrapper opens its stream again, even one closed before: SpotBugs reports the last wrapper.
                    Origin::Wraps(wrapped) => Some(self.key(context, keys, wrapped)).filter(|key| key.starts_with("value@")).map(Event::Open),
                    Origin::Not => {
                        let mut escaped: Vec<String> = Self::arguments(step).into_iter().map(|argument| self.key(context, keys, argument)).collect();
                        if let Some(body) = named_children(step).into_iter().find(|part| part.kind() == "class_body") {
                            escaped.extend(captured(context, body).into_iter().map(|name| self.key(context, keys, name)));
                        }
                        Some(Event::CloseAll(escaped))
                    }
                }
            }
            "resource" => Some(Event::Close(self.key(context, keys, step.child_by_field_name("value")?))),
            "explicit_constructor_invocation" => Some(Event::CloseAll(Self::arguments(step).into_iter().map(|argument| self.key(context, keys, argument)).collect())),
            "return_statement" => {
                let value = named_children(step).into_iter().find(|part| !part.kind().ends_with("comment"))?;
                Some(Event::Close(self.key(context, keys, value)))
            }
            "assignment_expression" => {
                let left = unwrap(step.child_by_field_name("left")?);
                let local = left.kind() == "identifier" && matches!(context.resolver.binding(left, context.text(left)), Some(crate::java::types::expr::Binding::Local(_)));
                (!local).then(|| Event::Close(self.key(context, keys, step.child_by_field_name("right").unwrap_or(left))))
            }
            "lambda_expression" => Some(Event::CloseAll(captured(context, step).into_iter().map(|name| self.key(context, keys, name)).collect())),
            "method_reference" => {
                let object = step.named_child(0).filter(|object| object.kind() == "identifier")?;
                Some(Event::Close(self.key(context, keys, object)))
            }
            "identifier" if parent(step).is_some_and(|holder| holder.kind() == "resource") => Some(Event::Close(self.key(context, keys, step))),
            _ => None,
        }
    }
    fn may_open(&self, context: &Context, step: Node) -> bool {
        match (step.kind(), origin(context, step)) {
            ("object_creation_expression" | "method_invocation", Origin::Fresh(_)) => !inner(context, step),
            ("object_creation_expression", Origin::Wraps(wrapped)) => !inner(context, step) && tracked_local(context, wrapped),
            _ => false,
        }
    }
    fn value(&self, context: &Context, node: Node, keys: &Keys) -> Option<String> {
        let node = unwrap(node);
        match (node.kind(), origin(context, node)) {
            ("null_literal", _) => Some(NULL.to_string()),
            (_, Origin::Wraps(inner)) => Some(self.key(context, keys, inner)),
            ("method_invocation", Origin::Fresh(_)) => Some(format!("value@{}", node.id())),
            _ => None,
        }
    }
    fn nulled(&self, context: &Context, test: Node, keys: &Keys) -> Option<(String, bool)> {
        let test = unwrap(test);
        if test.kind() != "binary_expression" {
            return None;
        }
        let operator = context.text(test.child_by_field_name("operator")?);
        let (left, right) = (unwrap(test.child_by_field_name("left")?), unwrap(test.child_by_field_name("right")?));
        let other = match (left.kind() == "null_literal", right.kind() == "null_literal") {
            (false, true) => left,
            (true, false) => right,
            _ => return None,
        };
        match operator {
            "==" => Some((self.key(context, keys, other), true)),
            "!=" => Some((self.key(context, keys, other), false)),
            _ => None,
        }
    }
}

/// The type SpotBugs names for a site: the finding is one per method and type, at the first site. A `new` has the
/// base class of its stream, a call the type it returns, a database resource its interface.
fn type_of(context: &Context, site: Node, kind: Kind) -> String {
    match (kind, site.kind()) {
        (Kind::Stream, "method_invocation") => context.resolver.resolve_call(site).map(|call| call.method.returns.erased().name()).unwrap_or_default(),
        (Kind::Stream, _) => {
            let name = context.resolver.type_of(site).map(|kind| kind.erased().name()).unwrap_or_default();
            STREAMS.iter().find(|base| is_a(context, &name, &[base])).map(|base| base.to_string()).unwrap_or(name)
        }
        (Kind::Connection, _) => "Connection".to_string(),
        (Kind::Statement, _) => "Statement".to_string(),
        (Kind::Prepared, _) => "PreparedStatement".to_string(),
    }
}

/// The line SpotBugs gives a site: the name of a call, the first line of the statement around a `new`.
fn line_of(context: &Context, site: Node) -> usize {
    if site.kind() == "method_invocation" {
        return site.child_by_field_name("name").map_or_else(|| context.line(site), |name| context.line(name));
    }
    let statement = ancestor(site, &["lambda_expression", "local_variable_declaration", "expression_statement", "return_statement", "throw_statement", "field_declaration"]);
    match statement {
        Some(lambda) if lambda.kind() == "lambda_expression" => lambda.child_by_field_name("body").map_or_else(|| context.line(site), |body| context.line(body)),
        Some(statement) => context.line(statement),
        None => context.line(site),
    }
}

pub fn open(context: &Context) {
    for body in super::bodies(context) {
        let text = context.text(body);
        if !["new", "getResourceAsStream", "getConnection", "createStatement", "prepare"].iter().any(|word| text.contains(word)) {
            continue;
        }
        let Some(label) = names::around(context, body) else { continue };
        let graph = cfg::build_with(context.file, body, &|_| false, true);
        let found = leaks(context, &graph, &Streams);
        // The sites of one stream and its wrappers are one finding, at the last of them.
        let mut last: BTreeMap<&str, usize> = BTreeMap::new();
        for site in (0..found.sites.len()).filter(|site| found.normal[*site]) {
            let slot = last.entry(found.opened[site].as_str()).or_insert(site);
            if found.sites[site].start_byte() > found.sites[*slot].start_byte() {
                *slot = site;
            }
        }
        let mut by_type: BTreeMap<(&'static str, String), usize> = BTreeMap::new();
        let mut kinds = Vec::new();
        for site in last.into_values() {
            let at = found.sites[site];
            let kind = match origin(context, at) {
                Origin::Fresh(kind) => kind,
                _ => Kind::Stream,
            };
            kinds.push((site, kind));
            let slot = by_type.entry((kind.pattern(), type_of(context, at, kind))).or_insert(site);
            if at.start_byte() < found.sites[*slot].start_byte() {
                *slot = site;
            }
        }
        let mut sites: Vec<usize> = by_type.into_values().collect();
        sites.sort_by_key(|site| found.sites[*site].start_byte());
        for site in sites {
            let at = &found.sites[site];
            let kind = kinds.iter().find(|(held, _)| *held == site).map_or(Kind::Stream, |(_, kind)| *kind);
            context.report_placed(kind.pattern(), *at, line_of(context, *at), kind.message(&label), place::function(&label), 2);
        }
    }
}
