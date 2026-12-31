//! FindOpenStream: a stream or a database resource that some way out of a method leaves open. OS_OPEN_STREAM and
//! ODR_OPEN_DATABASE_RESOURCE (priority 2) when a path without exceptions leaks it. The two `_EXCEPTION_PATH`
//! patterns (priority 3) never pass `-medium`, which is how nitpicker runs SpotBugs, so they are not reported.
//! Measured on SpotBugs 4.9.8:
//! - streams opened: `new` of a subtype of `InputStream`, `OutputStream`, `Reader`, `Writer` (classes of the file
//!   included, anonymous ones too) or `ZipFile`; `Files.newInputStream`, `newOutputStream`, `newBufferedReader`,
//!   `newBufferedWriter`, `newDirectoryStream`, `newByteChannel`; `Class.getResourceAsStream`. Not opened: sockets,
//!   `URL.openStream`, `RandomAccessFile`, channels, `Scanner`, the stream a method call or a parameter gives, a
//!   `ClassLoader`'s resource stream, and the memory streams (`ByteArray*`, `String*`, `CharArray*`, `Piped*`,
//!   `StringBufferInputStream`, and their subclasses), nor a stream that wraps one of those;
//! - a stream made around a stream that is a parameter, an instance field, `System.in` or `System.out` or an
//!   argument that may be one (`k ? in : null`), is no stream of the method's; around a call result, `null`, an
//!   array element, a cast, or a static field of another class it is;
//! - a stream made around a stream the method opened takes it over: only a close of the outermost one counts, and the
//!   leak is reported at the line of that outermost `new`. A close of an inner one (or of a middle one) closes nothing;
//! - `load`, `store` and `save` of `Properties` and `KeyStore` leave the stream to the method: it is still open after
//!   them. A subclass of `Properties` takes the stream, as any other call does;
//! - `getChannel()` on a stream hands it over to the channel, as a `close()` would;
//! - a stream, or a database resource, that is returned, stored into a field or array, handed to any call or to `new`
//!   of a class that is no stream, or used as a try-with-resources variable, is not leaked; a lambda that uses it takes
//!   nothing; outside `--spotbugs-exact` a stream handed to `super(...)` or `this(...)` is the constructor's (#4280);
//!   a `close()` on it (through any alias or cast) closes it, also in `finally`, also under `if (s != null)`
//!   (SpotBugs knows a stream the method opened is not null, so the other side of such a test is not followed);
//! - one finding per method and kind of the outermost stream (`InputStream`, `OutputStream`, `Reader`, `Writer`,
//!   `ZipFile`, and apart from those what `Files.newBufferedReader`, `newBufferedWriter`, `newDirectoryStream` and
//!   `newByteChannel` give), on the first leaking site in the order SpotBugs builds its
//!   blocks: the jump target of a branch before the code that follows it, handlers after everything else;
//! - the line is the one javac gives the instruction: that of the statement (of a variable, the one of its name), or
//!   of the last call finished before the `new` in it;
//! - database resources: `DriverManager.getConnection` and `DataSource.getConnection` give a `Connection`;
//!   `createStatement` gives a `Statement`, `prepareStatement` and `prepareCall` a `PreparedStatement`, on any
//!   connection but one that is a parameter. A `ResultSet` is never followed, and closing a connection does not close
//!   its statements. One finding per method and type, `may fail to close <type>`.
//!
//! Not followed: initializer blocks and field initializers (a method of its own for SpotBugs).
use super::super::{Context, names, place};
use super::flow::{Event, Keys, Resource, leaks};
use crate::engine::source::{ancestor, named_children, parent, walk};
use crate::java::flow::cfg::{self, Cfg, Exit, unwrap};
use crate::java::helpers::arguments;
use crate::java::types::model::flag;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use tree_sitter::Node;

pub const PATTERNS: &[&str] = &["OS_OPEN_STREAM", "ODR_OPEN_DATABASE_RESOURCE"];

const BASES: &[&str] = &[
    "java.io.InputStream",
    "java.io.OutputStream",
    "java.io.Reader",
    "java.io.Writer",
];
const ZIP: &str = "java.util.zip.ZipFile";
const MEMORY: &[&str] = &[
    "java.io.ByteArrayInputStream",
    "java.io.ByteArrayOutputStream",
    "java.io.StringReader",
    "java.io.StringWriter",
    "java.io.CharArrayReader",
    "java.io.CharArrayWriter",
    "java.io.StringBufferInputStream",
    "java.io.PipedInputStream",
    "java.io.PipedOutputStream",
    "java.io.PipedReader",
    "java.io.PipedWriter",
];
const FILES: &[(&str, &str)] = &[
    ("newInputStream", "java.io.InputStream"),
    ("newOutputStream", "java.io.OutputStream"),
    ("newBufferedReader", "java.io.BufferedReader"),
    ("newBufferedWriter", "java.io.BufferedWriter"),
    ("newDirectoryStream", "java.nio.file.DirectoryStream"),
    ("newByteChannel", "java.nio.channels.SeekableByteChannel"),
];
const KEEPERS: &[&str] = &["java.util.Properties", "java.security.KeyStore"];
const CONNECTION: &str = "java.sql.Connection";
const DATABASE: &[(&str, &str)] = &[
    ("createStatement", "Statement"),
    ("prepareStatement", "PreparedStatement"),
    ("prepareCall", "PreparedStatement"),
];

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Stream,
    Database,
}

struct Streams {
    mode: Mode,
    /// The objects that are no streams of the method's: memory streams, and what is made around them or around
    /// a stream the method got from outside.
    quiet: RefCell<HashSet<String>>,
}

fn is_a(context: &Context, name: &str, of: &str) -> bool {
    name == of || context.resolver.index.is_subtype(name, of)
}

/// The class a `new` makes, as written.
fn created(context: &Context, creation: Node) -> Option<String> {
    let written = creation.child_by_field_name("type")?;
    context.resolver.type_node(written).map(|kind| kind.erased().name())
}

/// The kind of stream a class is: its base class, or `ZipFile`.
fn kind_of_class(context: &Context, name: &str) -> Option<&'static str> {
    BASES
        .iter()
        .copied()
        .chain([ZIP])
        .find(|base| is_a(context, name, base))
}

fn memory(context: &Context, name: &str) -> bool {
    MEMORY.iter().any(|class| is_a(context, name, class))
}

/// The kind a call opens: a stream of `Files` or `Class.getResourceAsStream`.
fn factory(context: &Context, call: Node) -> Option<&'static str> {
    let name = context.text(call.child_by_field_name("name")?);
    let called = context.resolver.resolve_call(call)?;
    if called.declaring == "java.nio.file.Files" {
        return FILES.iter().find(|(method, _)| *method == name).map(|(_, kind)| *kind);
    }
    (called.declaring == "java.lang.Class" && name == "getResourceAsStream").then_some(BASES[0])
}

/// The type name a call opens as a database resource.
fn database(context: &Context, call: Node) -> Option<&'static str> {
    let name = context.text(call.child_by_field_name("name")?);
    let called = context.resolver.resolve_call(call)?;
    if name == "getConnection" {
        let owner = called.declaring.as_str();
        return (owner == "java.sql.DriverManager" || is_a(context, owner, "javax.sql.DataSource"))
            .then_some("Connection");
    }
    let shown = DATABASE.iter().find(|(method, _)| *method == name)?.1;
    is_a(context, &called.declaring, CONNECTION).then_some(shown)
}

/// Whether a call reads or writes a stream it is given and leaves it open.
fn leaves_open(context: &Context, call: Node) -> bool {
    let named = call
        .child_by_field_name("name")
        .is_some_and(|name| matches!(context.text(name), "load" | "store" | "save"));
    let on = call
        .child_by_field_name("object")
        .filter(|object| named && object.kind() != "super");
    on.and_then(|object| context.resolver.type_of(object))
        .is_some_and(|kind| KEEPERS.contains(&kind.erased().name().as_str()))
}

/// The expression whose value a `new` or a call stands for: a conditional it is an arm of, else itself.
fn holder(node: Node) -> Node {
    let mut top = node;
    while let Some(up) = parent(top) {
        let arm = up.kind() == "ternary_expression" && up.child_by_field_name("condition") != Some(top);
        if !(arm || up.kind() == "parenthesized_expression") {
            break;
        }
        top = up;
    }
    top
}

impl Streams {
    fn opened_here(&self, context: &Context, step: Node) -> bool {
        match (self.mode, step.kind()) {
            (Mode::Stream, "object_creation_expression") => created(context, step)
                .is_some_and(|class| kind_of_class(context, &class).is_some() && !memory(context, &class)),
            (Mode::Stream, "method_invocation") => factory(context, step).is_some(),
            (Mode::Database, "method_invocation") => database(context, step).is_some(),
            _ => false,
        }
    }

    /// The objects a value may be, for what hands it on: both arms of a conditional.
    fn objects(context: &Context, keys: &Keys, node: Node) -> Vec<String> {
        let node = unwrap(node);
        if node.kind() == "ternary_expression" {
            let arms = ["consequence", "alternative"]
                .into_iter()
                .filter_map(|field| node.child_by_field_name(field));
            let mut found: Vec<String> = arms.flat_map(|arm| Self::objects(context, keys, arm)).collect();
            found.push(keys.of(context, node));
            return found;
        }
        vec![keys.of(context, node)]
    }

    fn handed(&self, context: &Context, keys: &Keys, node: Node) -> Vec<Event> {
        Self::objects(context, keys, node)
            .into_iter()
            .map(Event::Close)
            .collect()
    }

    /// Whether a stream given to a constructor comes from outside the method, or is a memory stream.
    fn borrowed(&self, context: &Context, keys: &Keys, arg: Node) -> bool {
        let arg = unwrap(arg);
        match arg.kind() {
            "ternary_expression" => ["consequence", "alternative"]
                .into_iter()
                .filter_map(|field| arg.child_by_field_name(field))
                .any(|arm| self.borrowed(context, keys, arm)),
            "identifier" => {
                if let Some(crate::java::types::expr::Binding::Field(_, declaring, field)) =
                    context.resolver.binding(arg, context.text(arg))
                {
                    field.flags & flag::STATIC == 0 || declaring.name == "java.lang.System"
                } else {
                    let key = keys.of(context, arg);
                    key.starts_with("local:") || key.starts_with("field:") || self.quiet.borrow().contains(&key)
                }
            }
            "field_access" => match arg
                .child_by_field_name("object")
                .and_then(|object| context.resolver.receiver(object))
            {
                Some(crate::java::types::expr::Receiver::Static(class)) => class == "java.lang.System",
                _ => true,
            },
            _ => self.quiet.borrow().contains(&keys.of(context, arg)),
        }
    }

    /// The stream arguments of a constructor: those its parameter types say are streams.
    fn stream_arguments<'t>(context: &Context, creation: Node<'t>) -> Vec<Node<'t>> {
        let listed = arguments(creation);
        let formals = context
            .resolver
            .resolve_constructor(creation)
            .map(|call| call.method.parameters.clone());
        listed
            .into_iter()
            .enumerate()
            .filter(|(position, arg)| {
                let kind = match &formals {
                    Some(formals) => formals.get(*position).cloned(),
                    None => context.resolver.type_of(*arg),
                };
                kind.is_some_and(|kind| BASES.iter().any(|base| is_a(context, &kind.erased().name(), base)))
            })
            .map(|(_, arg)| arg)
            .collect()
    }

    fn creation(&self, context: &Context, step: Node, keys: &Keys, opened: &[String]) -> Vec<Event> {
        let class = created(context, step);
        let own = keys.of(context, holder(step));
        let Some(class) = class.filter(|class| kind_of_class(context, class).is_some()) else {
            return arguments(step)
                .into_iter()
                .flat_map(|arg| self.handed(context, keys, arg))
                .collect();
        };
        if memory(context, &class) {
            self.quiet.borrow_mut().insert(own);
            return Vec::new();
        }
        let streams = Self::stream_arguments(context, step);
        if streams.iter().any(|arg| self.borrowed(context, keys, *arg)) {
            self.quiet.borrow_mut().insert(own);
            return Vec::new();
        }
        let inner: Vec<String> = streams
            .iter()
            .flat_map(|arg| Self::objects(context, keys, *arg))
            .filter(|key| {
                opened
                    .iter()
                    .any(|object| !object.is_empty() && keys.covers(key, object))
            })
            .collect();
        if inner.is_empty() {
            return vec![Event::Open(own)];
        }
        inner
            .into_iter()
            .map(|inner| Event::Wrap {
                inner,
                outer: own.clone(),
            })
            .collect()
    }
}

impl Resource for Streams {
    fn event(&self, _context: &Context, _step: Node, _keys: &Keys) -> Option<Event> {
        None
    }
    fn opens(&self, context: &Context, step: Node) -> bool {
        self.opened_here(context, step)
    }
    fn fresh(&self, context: &Context, call: Node) -> bool {
        self.opened_here(context, call)
    }
    fn merges(&self) -> bool {
        true
    }
    fn events(&self, context: &Context, step: Node, keys: &Keys, opened: &[String]) -> Vec<Event> {
        match step.kind() {
            "object_creation_expression" => match self.mode {
                Mode::Stream => self.creation(context, step, keys, opened),
                Mode::Database => arguments(step)
                    .into_iter()
                    .flat_map(|arg| self.handed(context, keys, arg))
                    .collect(),
            },
            "method_invocation" => {
                let mut events = Vec::new();
                let object = step.child_by_field_name("object");
                if self.opened_here(context, step) {
                    let borrowed = self.mode == Mode::Database
                        && database(context, step).is_some_and(|shown| shown != "Connection")
                        && object.is_some_and(|object| keys.of(context, object).starts_with("local:"));
                    if !borrowed {
                        events.push(Event::Open(keys.of(context, holder(step))));
                    }
                }
                // `getChannel()` hands the stream over to the channel it returns.
                let closing = arguments(step).is_empty()
                    && step
                        .child_by_field_name("name")
                        .is_some_and(|name| matches!(context.text(name), "close" | "getChannel"));
                match object {
                    _ if self.mode == Mode::Stream && leaves_open(context, step) => {}
                    Some(object) if closing => events.push(Event::Close(keys.of(context, object))),
                    _ => events.extend(
                        arguments(step)
                            .into_iter()
                            .flat_map(|arg| self.handed(context, keys, arg)),
                    ),
                }
                events
            }
            "explicit_constructor_invocation" if super::super::hardened() => arguments(step)
                .into_iter()
                .flat_map(|arg| self.handed(context, keys, arg))
                .collect(),
            "assignment_expression" => {
                let left = step.child_by_field_name("left").map(unwrap);
                let stored = left.is_some_and(|left| match left.kind() {
                    "identifier" => !matches!(
                        context.resolver.binding(left, context.text(left)),
                        Some(crate::java::types::expr::Binding::Local(_))
                    ),
                    _ => true,
                });
                match step.child_by_field_name("right") {
                    Some(right) if stored => self.handed(context, keys, right),
                    _ => Vec::new(),
                }
            }
            "return_statement" => named_children(step)
                .into_iter()
                .find(|part| !part.kind().ends_with("comment"))
                .map_or_default(|value| self.handed(context, keys, value)),
            "resource" => step
                .child_by_field_name("value")
                .map_or_default(|value| self.handed(context, keys, value)),
            "identifier" if parent(step).is_some_and(|up| up.kind() == "resource") => self.handed(context, keys, step),
            "array_creation_expression" => {
                let listed = named_children(step)
                    .into_iter()
                    .find(|part| part.kind() == "array_initializer");
                listed.map_or_default(|listed| {
                    named_children(listed)
                        .into_iter()
                        .flat_map(|element| self.handed(context, keys, element))
                        .collect()
                })
            }
            _ => Vec::new(),
        }
    }
    fn decided(&self, context: &Context, test: Node, keys: &Keys, opened: &[String]) -> Option<bool> {
        let test = unwrap(test);
        if test.kind() != "binary_expression" {
            return None;
        }
        let operator = test
            .child_by_field_name("operator")
            .map(|operator| context.text(operator))?;
        let (left, right) = (
            unwrap(test.child_by_field_name("left")?),
            unwrap(test.child_by_field_name("right")?),
        );
        let value = match (left.kind(), right.kind()) {
            ("null_literal", _) => right,
            (_, "null_literal") => left,
            _ => return None,
        };
        let key = keys.of(context, value);
        let known = opened.iter().any(|object| !object.is_empty() && *object == key);
        match operator {
            "!=" if known => Some(true),
            "==" if known => Some(false),
            _ => None,
        }
    }
}

/// Where a block goes on to, in the order SpotBugs takes them: where its test fails first.
pub fn next_blocks(graph: &Cfg, block: usize) -> Vec<usize> {
    match &graph.blocks[block].exit {
        Exit::End => Vec::new(),
        Exit::Jump(to) => vec![*to],
        Exit::Branch(_, holds, fails) => vec![*fails, *holds],
        Exit::Any(all) => {
            let looped = all.len() == 2
                && graph.blocks[all[0]]
                    .steps
                    .first()
                    .is_some_and(|step| step.kind() == "enhanced_for_statement");
            if looped { vec![all[1], all[0]] } else { all.clone() }
        }
    }
}

/// The order SpotBugs meets the blocks in: a branch's jump target before the code after it, handlers last.
fn order(graph: &Cfg) -> Vec<usize> {
    let mut seen = vec![false; graph.blocks.len()];
    let mut queue = VecDeque::from([0usize]);
    let mut deferred: VecDeque<usize> = VecDeque::new();
    let mut found = Vec::new();
    seen[0] = true;
    while let Some(block) = queue.pop_front().or_else(|| {
        loop {
            let next = deferred.pop_front()?;
            if !seen[next] {
                seen[next] = true;
                break Some(next);
            }
        }
    }) {
        found.push(block);
        let here = &graph.blocks[block];
        for to in next_blocks(graph, block).into_iter().map(|to| through(graph, to)) {
            if !seen[to] {
                seen[to] = true;
                queue.push_back(to);
            }
        }
        deferred.extend(here.catches.iter().flatten().map(|catch| catch.block));
    }
    found
}

/// The block after the empty blocks that only jump on: SpotBugs has no block for them.
pub fn through(graph: &Cfg, mut block: usize) -> usize {
    for _ in 0..graph.blocks.len() {
        match &graph.blocks[block].exit {
            Exit::Jump(to) if graph.blocks[block].steps.is_empty() => block = *to,
            _ => break,
        }
    }
    block
}

/// The line javac gives a `new` or a call: that of its statement (of a variable, of its name), or of the last
/// call that finished before it.
pub(super) fn line_of(context: &Context, site: Node) -> usize {
    const STATEMENTS: &[&str] = &[
        "local_variable_declaration",
        "expression_statement",
        "return_statement",
        "resource",
    ];

    let call_line = |call: Node| {
        call.child_by_field_name("arguments")
            .map_or_else(|| context.line(call), |list| context.line(list))
    };
    if site.kind() == "method_invocation" {
        return call_line(site);
    }
    let Some(statement) = ancestor(site, STATEMENTS) else {
        return context.line(site);
    };
    let start = match statement.kind() {
        "local_variable_declaration" => {
            let declarator =
                ancestor(site, &["variable_declarator"]).and_then(|declarator| declarator.child_by_field_name("name"));
            declarator.map_or_else(|| context.line(statement), |name| context.line(name))
        }
        "resource" => statement
            .child_by_field_name("name")
            .map_or_else(|| context.line(statement), |name| context.line(name)),
        "expression_statement" => match named_children(statement).into_iter().next() {
            Some(expression) if expression.kind() == "assignment_expression" => expression
                .child_by_field_name("operator")
                .map_or_else(|| context.line(expression), |operator| context.line(operator)),
            Some(expression) if expression.kind() == "method_invocation" => call_line(expression),
            _ => context.line(statement),
        },
        _ => context.line(statement),
    };
    let mut last: Option<(usize, usize)> = None;
    walk(statement, |node| {
        let earlier = node.kind() == "method_invocation" && node.end_byte() <= site.start_byte();
        let outside = || {
            ancestor(node, &["lambda_expression", "class_body"])
                .is_none_or(|inside| inside.start_byte() < statement.start_byte())
        };
        if earlier && last.is_none_or(|(end, _)| node.end_byte() >= end) && outside() {
            last = Some((node.end_byte(), call_line(node)));
        }
    });
    last.map_or(start, |(_, line)| line)
}

/// Where each site's step is met first, as a position in the order of the blocks.
pub(super) fn ranks(graph: &Cfg, sites: &[Node]) -> Vec<usize> {
    let order = order(graph);
    let mut first: HashMap<usize, usize> = HashMap::new();
    let mut position = 0;
    for block in order {
        for step in &graph.blocks[block].steps {
            first.entry(step.id()).or_insert(position);
            position += 1;
        }
    }
    sites
        .iter()
        .map(|site| first.get(&site.id()).copied().unwrap_or(usize::MAX))
        .collect()
}

pub fn open(context: &Context) {
    for body in super::bodies(context) {
        let text = context.text(body);
        if ![
            "new",
            "getResourceAsStream",
            "getConnection",
            "createStatement",
            "prepare",
        ]
        .iter()
        .any(|word| text.contains(word))
        {
            continue;
        }
        let Some(label) = names::around(context, body) else {
            continue;
        };
        let graph = cfg::build_with(context.file, body, &|_| Vec::new(), true);
        for (mode, pattern) in [(Mode::Stream, PATTERNS[0]), (Mode::Database, PATTERNS[1])] {
            if !context.wants(&[pattern]) {
                continue;
            }
            let resource = Streams {
                mode,
                quiet: RefCell::new(HashSet::new()),
            };
            let found = leaks(context, &graph, &resource);
            let rank = ranks(&graph, &found.sites);
            let mut chosen: HashMap<String, usize> = HashMap::new();
            for site in (0..found.sites.len()).filter(|site| found.normal[*site]) {
                let at = found.at[site];
                let kind = match mode {
                    Mode::Stream => outermost(context, at),
                    Mode::Database => database(context, at).map(str::to_string),
                };
                let Some(kind) = kind else { continue };
                let best = chosen.entry(kind).or_insert(site);
                if rank[site] < rank[*best] {
                    *best = site;
                }
            }
            for (kind, site) in chosen {
                let at = found.at[site];
                let message = match mode {
                    Mode::Stream => format!("{label} may fail to close stream"),
                    Mode::Database => format!("{label} may fail to close {kind}"),
                };
                context.report_placed(pattern, at, line_of(context, at), message, place::function(&label), 2);
            }
        }
    }
}

/// The kind of the stream a site stands for now: that of the outermost `new` or call.
fn outermost(context: &Context, at: Node) -> Option<String> {
    match at.kind() {
        "object_creation_expression" => created(context, at)
            .and_then(|class| kind_of_class(context, &class))
            .map(str::to_string),
        _ => factory(context, at).map(str::to_string),
    }
}
