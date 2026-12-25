//! TransformerFactoryDetector (XXE_DTD_TRANSFORM_FACTORY, XXE_XSLT_TRANSFORM_FACTORY), SchemaFactoryDetector
//! (XXE_SCHEMA_FACTORY) and ValidatorDetector (XXE_VALIDATOR), measured on test code. What is reported is a call of
//! one of the JDK classes below, written against that class itself (a subclass is not), once per method, pattern
//! and line, on the line of the call:
//! - `TransformerFactory.newInstance` (any overload; written against `SAXTransformerFactory` too, also through
//!   an instance), priority 2, as the pair XXE_DTD_TRANSFORM_FACTORY and XXE_XSLT_TRANSFORM_FACTORY. The factory
//!   need not be used: `newTransformer`, `newTemplates` and `newDefaultInstance` are not reported. The first is
//!   dropped by the secure-processing feature or the DTD attribute, the second by the feature or the stylesheet
//!   attribute.
//! - `SchemaFactory.newSchema` (every overload), priority 1, XXE_SCHEMA_FACTORY; dropped by the secure-processing
//!   feature, or by the DTD and the schema properties both.
//! - `Validator.validate` (both overloads), priority 1, XXE_VALIDATOR; dropped like the schema factory.
//!
//! The settings are those of the whole method (a lambda is its own, a constructor holds the initializers it runs),
//! before or after the call, on any object of any class. Only the calls named below count, by the last two constants
//! javac loads with `ldc` (see `parsers`) before the call:
//! - `setFeature`: the last one is `http://javax.xml.XMLConstants/feature/secure-processing` and the value is the
//!   constant `true` (what javac last writes for it: a `?:` ends with its alternative). `Boolean.TRUE`, a variable
//!   or a call set nothing. The transformer factory takes the setting back when the value ends in `false`: the
//!   constant, a `?:` ending in it, `!x`, `&&`, `||`, a comparison. The schema factory and the validator never do.
//! - `setAttribute` (transformer factory) and `setProperty` (schema factory, validator): the name is the last but
//!   one and the value the last, the constant empty string. The names are `ACCESS_EXTERNAL_DTD`
//!   (`http://javax.xml.XMLConstants/property/accessExternalDTD`) and `ACCESS_EXTERNAL_STYLESHEET`
//!   (`.../accessExternalStylesheet`) for the transformer factory, `ACCESS_EXTERNAL_DTD` and `ACCESS_EXTERNAL_SCHEMA`
//!   (`.../accessExternalSchema`) for the other two. The transformer factory takes the setting back when the call
//!   has the name as the last or last but one constant and anything but that value (`setAttribute(DTD, v)` with a
//!   variable, `setAttribute(DTD, "all")`); the others keep it.
use super::super::Context;
use super::super::idioms::Compiled;
use super::super::idioms::encoding::written_owner;
use super::super::place;
use super::super::taint::lines::line as invoke_line;
use super::super::tls::values::constant_flag;
use super::parsers::{Load, loads, recent};
use crate::engine::source::named_children;
use crate::java::types::expr::{Receiver, unwrap};
use tree_sitter::Node;

pub const DTD_TRANSFORM: &str = "XXE_DTD_TRANSFORM_FACTORY";
pub const XSLT_TRANSFORM: &str = "XXE_XSLT_TRANSFORM_FACTORY";
pub const SCHEMA: &str = "XXE_SCHEMA_FACTORY";
pub const VALIDATOR: &str = "XXE_VALIDATOR";

const TRANSFORMERS: &[&str] = &[
    "javax.xml.transform.TransformerFactory",
    "javax.xml.transform.sax.SAXTransformerFactory",
];
const SCHEMA_FACTORY: &str = "javax.xml.validation.SchemaFactory";
const VALIDATOR_CLASS: &str = "javax.xml.validation.Validator";

const SECURE: &str = "http://javax.xml.XMLConstants/feature/secure-processing";
const DTD: &str = "http://javax.xml.XMLConstants/property/accessExternalDTD";
const STYLESHEET: &str = "http://javax.xml.XMLConstants/property/accessExternalStylesheet";
const SCHEMAS: &str = "http://javax.xml.XMLConstants/property/accessExternalSchema";

/// What the calls of a method set: the transformer factory's settings, which a later call can take back, and
/// those of the schema factory and the validator, which stay.
#[derive(Default)]
struct Settings {
    transform_secure: bool,
    transform_dtd: bool,
    transform_stylesheet: bool,
    secure: bool,
    dtd: bool,
    schema: bool,
}

fn text(load: Option<&Load>) -> Option<&str> {
    match load {
        Some(Load::Text(text)) => Some(text),
        _ => None,
    }
}

/// What javac writes last for a `boolean` argument: `true` or `false` for the constants and for what ends in one,
/// nothing for a variable or a call.
fn last_flag(context: &Context, node: Node) -> Option<bool> {
    let node = unwrap(node);
    if let Some(value) = constant_flag(context, node) {
        return Some(value);
    }
    let operator = || {
        node.child_by_field_name("operator")
            .map(|operator| context.text(operator))
    };
    match node.kind() {
        "ternary_expression" => last_flag(context, node.child_by_field_name("alternative")?),
        "unary_expression" if operator() == Some("!") => Some(false),
        "binary_expression" if matches!(operator(), Some("&&" | "||" | "==" | "!=" | "<" | "<=" | ">" | ">=")) => {
            Some(false)
        }
        _ => None,
    }
}

fn settings(context: &Context, nodes: &[Node], marks: &[(usize, Node, Load)]) -> Settings {
    let mut set = Settings::default();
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
        if given.len() != 2 {
            continue;
        }
        let (last, before) = recent(marks, index, call);
        match name {
            "setFeature" if text(last) == Some(SECURE) => match last_flag(context, given[1]) {
                Some(true) => {
                    set.transform_secure = true;
                    set.secure = true;
                }
                Some(false) => set.transform_secure = false,
                None => {}
            },
            "setAttribute" => {
                let empty = text(last) == Some("");
                for (wanted, flag) in [
                    (DTD, &mut set.transform_dtd),
                    (STYLESHEET, &mut set.transform_stylesheet),
                ] {
                    let named_before = text(before) == Some(wanted);
                    if named_before || text(last) == Some(wanted) {
                        *flag = named_before && empty;
                    }
                }
            }
            "setProperty" if text(last) == Some("") => {
                set.dtd |= text(before) == Some(DTD);
                set.schema |= text(before) == Some(SCHEMAS);
            }
            _ => {}
        }
    }
    set
}

/// The class a call names in the class file: the class written before a static call or the type of the value.
fn owner(context: &Context, own: &str, call: Node) -> Option<String> {
    if let Some(Receiver::Static(class)) = call
        .child_by_field_name("object")
        .and_then(|object| context.resolver.receiver(object))
    {
        return Some(class);
    }
    written_owner(context, own, call)
}

pub fn check(context: &Context, own: &str, methods: &[Compiled]) {
    for method in methods {
        let calls: Vec<(Node, &str, String)> = method
            .nodes
            .iter()
            .copied()
            .filter(|node| node.kind() == "method_invocation")
            .filter_map(|call| {
                let name = context.text(call.child_by_field_name("name")?);
                let owner = owner(context, own, call)?;
                let wanted = match name {
                    "newInstance" => TRANSFORMERS.contains(&owner.as_str()),
                    "newSchema" => owner == SCHEMA_FACTORY,
                    "validate" => owner == VALIDATOR_CLASS,
                    _ => false,
                };
                wanted.then(|| (call, name, owner.rsplit('.').next().unwrap_or_default().to_string()))
            })
            .collect();
        if calls.is_empty() {
            continue;
        }
        let set = settings(context, &method.nodes, &loads(context, &method.nodes));
        let mut seen: Vec<(&str, usize)> = Vec::new();
        for (call, name, simple) in calls {
            let line = invoke_line(context, call);
            let shown = format!("{simple}.newInstance(...)");
            let found: Vec<(&'static str, u8, String, Vec<String>)> = match name {
                "newInstance" => [
                    (
                        DTD_TRANSFORM,
                        set.transform_dtd,
                        format!("The use of {shown} (TransformerFactory) is vulnerable to XML External Entity attacks"),
                    ),
                    (
                        XSLT_TRANSFORM,
                        set.transform_stylesheet,
                        format!("The use of {shown} is vulnerable to XSLT External Entity attacks"),
                    ),
                ]
                .into_iter()
                .filter(|(_, safe, _)| !set.transform_secure && !safe)
                .map(|(pattern, _, message)| (pattern, 2, message, vec![shown.clone()]))
                .collect(),
                "newSchema" if !set.secure && !(set.dtd && set.schema) => {
                    vec![(
                        SCHEMA,
                        1,
                        "XML schema processing is vulnerable to XML External Entity attacks".to_string(),
                        Vec::new(),
                    )]
                }
                "validate" if !set.secure && !(set.dtd && set.schema) => {
                    vec![(
                        VALIDATOR,
                        1,
                        "XML validation is vulnerable to XML External Entity attacks".to_string(),
                        Vec::new(),
                    )]
                }
                _ => Vec::new(),
            };
            for (pattern, priority, message, arguments) in found {
                if seen.contains(&(pattern, line)) {
                    continue;
                }
                seen.push((pattern, line));
                context.report_listed(
                    pattern,
                    call,
                    line,
                    message,
                    place::function(&method.label),
                    priority,
                    arguments,
                );
            }
        }
    }
}
