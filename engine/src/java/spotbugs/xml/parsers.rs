//! XxeDetector and XmlStreamReaderDetector, measured on test code. Each call of a parsing method of one of the JDK
//! classes below, written against that class itself (not a subclass or a wider interface, `XMLFilter` for one), is
//! reported at priority 2 on the line of the call, once per method, pattern and line, unless its method holds a
//! call that makes FindSecBugs treat the parser as configured:
//! - XXE_DOCUMENT `DocumentBuilder.parse`, XXE_SAXPARSER `SAXParser.parse`, XXE_XMLREADER `XMLReader.parse`,
//!   XXE_XPATH `XPathExpression.evaluate` with an `InputSource` (not `XPath.evaluate`): a call named `setFeature`
//!   (written against any class, a class of one's own too, with any value) whose argument list was last preceded by
//!   the constant `http://apache.org/xml/features/disallow-doctype-decl` or
//!   `http://javax.xml.XMLConstants/feature/secure-processing`, or a call named `setEntityResolver` written against
//!   any interface (not a class: `DocumentBuilder` and `XMLFilterImpl` do not count). Nothing else counts: other
//!   features, `setProperty`, `setAttribute`, `setXIncludeAware`. The call may be before or after the parse and
//!   on another factory, but must be in the same method (a lambda is its own).
//! - XXE_XMLSTREAMREADER, `createXMLStreamReader`, `createXMLEventReader` and `createFilteredReader` of
//!   `XMLInputFactory`: a call named `setProperty` with two arguments, the second `false` (a constant, `Boolean.FALSE`
//!   or `Boolean.valueOf` of one), whose argument list was last preceded by `javax.xml.stream.supportDTD` or
//!   `javax.xml.stream.isSupportingExternalEntities`. The rest does not count, `setFeature` and the calls above neither.
//! "Last preceded by" is the last `ldc` javac writes before the call: a string constant (not a part of a joined
//! string, a `case` label or an annotation value), an `int` outside the `short` range, a `float` other than 0, 1
//! and 2, or a class literal replace the one before. A name in a local that is not `final` is the constant of the
//! store, not of the call.
use super::super::Context;
use super::super::crypto::material::constant_variable;
use super::super::idioms::Compiled;
use super::super::idioms::encoding::written_owner;
use super::super::place;
use super::super::taint::lines::line as invoke_line;
use super::super::tls::values::constant_flag;
use crate::engine::source::{ancestor, named_children, parent};
use crate::java::types::constant::Constant;
use tree_sitter::Node;

pub const DOCUMENT: &str = "XXE_DOCUMENT";
pub const SAX_PARSER: &str = "XXE_SAXPARSER";
pub const XML_READER: &str = "XXE_XMLREADER";
pub const XPATH: &str = "XXE_XPATH";
pub const STREAM_READER: &str = "XXE_XMLSTREAMREADER";

/// The pattern, the class a call is written against, the methods and the name the message gives the class.
const PARSES: &[(&str, &str, &[&str], &str)] = &[
    (
        DOCUMENT,
        "javax.xml.parsers.DocumentBuilder",
        &["parse"],
        "DocumentBuilder",
    ),
    (SAX_PARSER, "javax.xml.parsers.SAXParser", &["parse"], "SAXParser"),
    (XML_READER, "org.xml.sax.XMLReader", &["parse"], "XMLReader"),
    (XPATH, "javax.xml.xpath.XPathExpression", &["evaluate"], "XPath API"),
    (
        STREAM_READER,
        "javax.xml.stream.XMLInputFactory",
        &["createXMLStreamReader", "createXMLEventReader", "createFilteredReader"],
        "",
    ),
];

const FEATURES: &[&str] = &[
    "http://apache.org/xml/features/disallow-doctype-decl",
    "http://javax.xml.XMLConstants/feature/secure-processing",
];
const PROPERTIES: &[&str] = &[
    "javax.xml.stream.supportDTD",
    "javax.xml.stream.isSupportingExternalEntities",
];

/// What javac loads with `ldc`, as far as it matters: a string, or something else that replaces it.
pub(super) enum Load {
    Text(String),
    Other,
}

/// The `ldc` of a node, when it is the whole of a constant expression.
fn load(context: &Context, node: Node) -> Option<Load> {
    let named_here = parent(node).is_some_and(|holder| {
        ["name", "field"]
            .iter()
            .any(|role| holder.child_by_field_name(role) == Some(node))
    });
    if named_here || ancestor(node, &["annotation", "marker_annotation", "switch_label"]).is_some() {
        return None;
    }
    let resolver = context.resolver;
    match node.kind() {
        "class_literal" => (!named_children(node).iter().any(|kind| {
            matches!(
                kind.kind(),
                "integral_type" | "floating_point_type" | "boolean_type" | "void_type"
            )
        }))
        .then_some(Load::Other),
        "string_literal" | "identifier" | "field_access" | "binary_expression" | "ternary_expression" => {
            if resolver.constant_boolean(node).is_some() {
                return None;
            }
            let text = resolver
                .constant_string(node)
                .or_else(|| constant_variable(context, node).and_then(|value| resolver.constant_string(value)));
            if let Some(text) = text {
                let joined = parent(node).is_some_and(|holder| {
                    holder.kind() == "binary_expression"
                        && holder
                            .child_by_field_name("operator")
                            .is_some_and(|operator| context.text(operator) == "+")
                });
                return (!joined).then_some(Load::Text(text));
            }
            number(context, node)
        }
        "decimal_integer_literal"
        | "hex_integer_literal"
        | "octal_integer_literal"
        | "binary_integer_literal"
        | "decimal_floating_point_literal"
        | "hex_floating_point_literal"
        | "character_literal"
        | "unary_expression"
        | "cast_expression" => number(context, node),
        _ => None,
    }
}

/// A number javac loads with `ldc`: `int`s and `char`s too big for `sipush`, `float`s that are not 0, 1 or 2.
fn number(context: &Context, node: Node) -> Option<Load> {
    let big = match context.resolver.constant_number(node)? {
        Constant::Int(value) => i16::try_from(value).is_err(),
        Constant::Char(value) => value > i16::MAX as u16,
        Constant::Float(value) => ![0.0, 1.0, 2.0].contains(&value),
        _ => false,
    };
    big.then_some(Load::Other)
}

/// The loads of a method in the order of its code, with the position of each node in it, and none inside another.
pub(super) fn loads<'a>(context: &Context, nodes: &[Node<'a>]) -> Vec<(usize, Node<'a>, Load)> {
    let mut found: Vec<(usize, Node, Load)> = Vec::new();
    for (index, node) in nodes.iter().copied().enumerate() {
        let inside = found.last().is_some_and(|(_, whole, _)| {
            whole.start_byte() <= node.start_byte() && node.end_byte() <= whole.end_byte()
        });
        if let Some(wanted) = Some(node).filter(|_| !inside).and_then(|node| load(context, node)) {
            found.push((index, node, wanted));
        }
    }
    found
}

/// The last two constants javac loads before a call has been made, the last one first, among its own arguments too.
pub(super) fn recent<'l>(
    loads: &'l [(usize, Node, Load)],
    index: usize,
    call: Node,
) -> (Option<&'l Load>, Option<&'l Load>) {
    let within = |node: Node| call.start_byte() <= node.start_byte() && node.end_byte() <= call.end_byte();
    let mut seen = loads
        .iter()
        .rev()
        .filter(|(at, node, _)| *at < index || within(*node))
        .map(|(_, _, load)| load);
    (seen.next(), seen.next())
}

/// Whether the last constant javac loads before a call has been made is one of these strings.
fn after(loads: &[(usize, Node, Load)], index: usize, call: Node, names: &[&str]) -> bool {
    matches!(recent(loads, index, call).0, Some(Load::Text(text)) if names.contains(&text.as_str()))
}

/// `false` as an argument: a constant, `Boolean.FALSE`, `Boolean.valueOf(false)`, or a `?:` of such.
fn off(context: &Context, node: Node) -> bool {
    let node = crate::java::types::expr::unwrap(node);
    let boolean =
        |part: Option<Node>| part.is_some_and(|part| matches!(context.text(part), "Boolean" | "java.lang.Boolean"));
    match node.kind() {
        "field_access" if boolean(node.child_by_field_name("object")) => node
            .child_by_field_name("field")
            .is_some_and(|field| context.text(field) == "FALSE"),
        "method_invocation"
            if boolean(node.child_by_field_name("object"))
                && node
                    .child_by_field_name("name")
                    .is_some_and(|name| context.text(name) == "valueOf") =>
        {
            node.child_by_field_name("arguments")
                .map(named_children)
                .is_some_and(|given| given.len() == 1 && off(context, given[0]))
        }
        "ternary_expression" if constant_flag(context, node).is_none() => ["consequence", "alternative"]
            .iter()
            .all(|side| node.child_by_field_name(side).is_some_and(|side| off(context, side))),
        _ => constant_flag(context, node) == Some(false),
    }
}

/// What the calls of a method configure: the settings the `XxeDetector` patterns look for, and those of the stream readers.
struct Configured {
    parsers: bool,
    streams: bool,
}

fn configured(context: &Context, own: &str, nodes: &[Node], loads: &[(usize, Node, Load)]) -> Configured {
    let mut found = Configured {
        parsers: false,
        streams: false,
    };
    for (index, call) in nodes
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, node)| node.kind() == "method_invocation")
    {
        let Some(name) = call.child_by_field_name("name").map(|written| context.text(written)) else {
            continue;
        };
        let given = call
            .child_by_field_name("arguments")
            .map(named_children)
            .unwrap_or_default();
        match name {
            "setFeature" => found.parsers |= after(loads, index, call, FEATURES),
            "setEntityResolver" => {
                let owner = written_owner(context, own, call);
                found.parsers |=
                    owner.is_some_and(|owner| context.resolver.index.get(&owner).is_some_and(|info| info.is_interface));
            }
            "setProperty" => {
                found.streams |= given.len() == 2 && off(context, given[1]) && after(loads, index, call, PROPERTIES)
            }
            _ => {}
        }
    }
    found
}

/// The pattern a call is reported as, and the message arguments SpotBugs lists with it.
fn parse(context: &Context, own: &str, call: Node) -> Option<(&'static str, String, Vec<String>)> {
    let name = context.text(call.child_by_field_name("name")?);
    let owner = written_owner(context, own, call)?;
    let (pattern, _, _, kind) = PARSES
        .iter()
        .find(|(_, class, methods, _)| *class == owner && methods.contains(&name))?;
    if *pattern == XPATH
        && !context
            .resolver
            .resolve_call(call)?
            .method
            .parameters
            .first()
            .is_some_and(|first| first.name() == "org.xml.sax.InputSource")
    {
        return None;
    }
    if *pattern == STREAM_READER {
        return Some((
            pattern,
            "The XML parsing is vulnerable to XML External Entity attacks".to_string(),
            Vec::new(),
        ));
    }
    let shown = format!("{}.{name}(...)", owner.rsplit('.').next().unwrap_or_default());
    Some((
        pattern,
        format!("The use of {shown} ({kind}) is vulnerable to XML External Entity attacks"),
        vec![shown],
    ))
}

pub fn check(context: &Context, own: &str, methods: &[Compiled]) {
    for method in methods {
        let marks = loads(context, &method.nodes);
        let set = configured(context, own, &method.nodes, &marks);
        let mut seen: Vec<(&str, usize)> = Vec::new();
        for call in method
            .nodes
            .iter()
            .copied()
            .filter(|node| node.kind() == "method_invocation")
        {
            let Some((pattern, message, arguments)) = parse(context, own, call) else {
                continue;
            };
            let line = invoke_line(context, call);
            if (if pattern == STREAM_READER {
                set.streams
            } else {
                set.parsers
            }) || seen.contains(&(pattern, line))
            {
                continue;
            }
            seen.push((pattern, line));
            context.report_listed(
                pattern,
                call,
                line,
                message,
                place::function(&method.label),
                2,
                arguments,
            );
        }
    }
}
