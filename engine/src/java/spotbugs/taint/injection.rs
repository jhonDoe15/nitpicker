//! The injection sinks of FindSecBugs' `PATTERNS` (Java and Scala), from `injection-sinks.tsv`, and the call each sink names in the compiled code, as SpotBugs prints it.
//!
//! What the experiments show:
//! - A call is a sink when the class it names in the compiled code, or any superclass or interface of that class,
//!   has a row for the method's name and erased parameter types. Overriding the method changes nothing, and
//!   constructors count too: `new Sub(path)` of a `File` subclass is a sink, and so is its `super(path)`.
//! - The finding names the call as compiled: the class the call names, with the method's descriptor.
//! - With several sink positions, the last position whose value is not a safe value that comes from no parameter
//!   decides the finding alone, as a single sink argument would. The receiver of a `this` sink comes after the
//!   arguments.
//! - The redirect, open origin and outgoing-request patterns come from FindSecBugs plugin detectors, which match the
//!   class a call names exactly (`exact` rows): a wrapper or another implementation of the response is no sink. A
//!   header is a redirect only when its name is the constant `Location`, and an open origin only when it is
//!   `Access-Control-Allow-Origin`, both in any case. `markup` holds the sinks of text appended to tags.
//! - The XSS and response splitting sinks come from the taint configuration and follow the general rule (a subclass or
//!   wrapper of the response is a sink too); javax only, as FindSecBugs 1.14.0 lists no jakarta rows for them. A value
//!   an encoder tagged for the pattern (`cleaned`) is no finding, and the last position whose value is neither safe nor
//!   tagged decides. Response splitting reports tainted values only, at priority 2.
use super::markup;
use crate::engine::source::children;
use crate::java::spotbugs::Context;
use crate::java::spotbugs::names;
use crate::java::types::expr::Call;
use crate::java::types::model::Type;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::OnceLock;
use tree_sitter::Node;

pub const PATTERNS: &[&str] = &[
    "PATH_TRAVERSAL_IN",
    "PATH_TRAVERSAL_OUT",
    "SQL_INJECTION_JDBC",
    "SQL_INJECTION_SPRING_JDBC",
    "SQL_INJECTION_JPA",
    "COMMAND_INJECTION",
    "LDAP_INJECTION",
    "SCALA_PATH_TRAVERSAL_IN",
    "SCALA_COMMAND_INJECTION",
    "UNVALIDATED_REDIRECT",
    "URLCONNECTION_SSRF_FD",
    "XSS_SERVLET",
    "HTTP_RESPONSE_SPLITTING",
    "SQL_INJECTION",
    "SQL_INJECTION_HIBERNATE",
    "SQL_INJECTION_JDO",
    "SQL_INJECTION_TURBINE",
    "SQL_INJECTION_VERTX",
    "SCALA_SQL_INJECTION_SLICK",
    "SCALA_SQL_INJECTION_ANORM",
    "CRLF_INJECTION_LOGS",
    "XPATH_INJECTION",
    "SPEL_INJECTION",
    "EL_INJECTION",
    "SCRIPT_ENGINE_INJECTION",
    "OGNL_INJECTION",
    "SEAM_LOG_INJECTION",
    "SCALA_XSS_MVC_API",
    "EXTERNAL_CONFIG_CONTROL",
    "SMTP_HEADER_INJECTION",
    "HTTP_PARAMETER_POLLUTION",
    "BEAN_PROPERTY_INJECTION",
    "SPRING_FILE_DISCLOSURE",
    "STRUTS_FILE_DISCLOSURE",
    "REQUESTDISPATCHER_FILE_DISCLOSURE",
    "XSS_JSP_PRINT",
    "FORMAT_STRING_MANIPULATION",
    "TRUST_BOUNDARY_VIOLATION",
    markup::PATTERN,
    CORS,
];

/// Its constant values are judged by `misused::settings`.
pub const CORS: &str = "PERMISSIVE_CORS";

/// One sink row: the pattern, the argument positions, whether the receiver (`this`) is a sink, the call is a
/// header whose name must be the pattern's own (`header`, see `header_named`), the receiver must hold a tag
/// (`markup`), only a call that names this very class counts (`exact`), or the class must be one SpotBugs can read
/// (`seen`), and the erased return type the method must have, when the row names one.
#[derive(Clone)]
struct Row {
    pattern: &'static str,
    positions: Vec<usize>,
    receiver: bool,
    header: bool,
    exact: bool,
    seen: bool,
    markup: bool,
    returns: Option<String>,
}

/// The rows of one class and method, one per pattern; no rows for a method that is not a sink.
type Rows = HashMap<(String, String, String), Vec<Row>>;

fn rows() -> &'static Rows {
    static ROWS: OnceLock<Rows> = OnceLock::new();
    ROWS.get_or_init(|| {
        let mut rows = Rows::new();
        for line in include_str!("injection-sinks.tsv")
            .lines()
            .filter(|line| !line.starts_with('#') && !line.is_empty())
        {
            let parts: Vec<&str> = line.split('\t').collect();
            let (pattern, owner, name, parameters, positions, returns) = match parts[..] {
                [pattern, owner, name, parameters, positions] => (pattern, owner, name, parameters, positions, None),
                [pattern, owner, name, parameters, positions, returns] => {
                    (pattern, owner, name, parameters, positions, Some(returns.to_string()))
                }
                _ => continue,
            };
            let tokens: Vec<&str> = positions.split(',').collect();
            let flag = |name: &str| tokens.contains(&name);
            let (receiver, header, exact, seen) = (flag("this"), flag("header"), flag("exact"), flag("seen"));
            let positions: Vec<usize> = tokens.iter().filter_map(|position| position.parse().ok()).collect();
            let found = PATTERNS.iter().find(|known| **known == pattern).map(|pattern| Row {
                pattern,
                positions,
                receiver,
                header,
                exact,
                seen,
                markup: flag("markup"),
                returns,
            });
            rows.entry((owner.to_string(), name.to_string(), parameters.to_string()))
                .or_default()
                .extend(found);
        }
        rows
    })
}

/// A sink call: the pattern, the positions of its sink arguments, whether its receiver is a sink and whether it
/// is a header call, and the call as the finding names it.
pub struct Sink {
    pub pattern: &'static str,
    pub positions: Vec<usize>,
    pub receiver: bool,
    pub header: bool,
    /// The receiver must hold a tag, see `markup`.
    pub markup: bool,
    /// The node is the value itself, a part of a string `+`, and not a call.
    pub appended: bool,
    pub named: String,
}

/// The rows of a method named on a value of class `start`, for each pattern from the nearest class on the way up
/// that has one. The walk expands only classes SpotBugs can see, so a hidden class between the call's class and a
/// sink class ends it, and a class whose rows are all `-` ends it too.
/// Rows of different patterns found on the way up are all kept: a wrapper class and the interface it implements
/// can each make the call a sink of another pattern. A row that names a return type other than `returns` does not
/// count.
fn rows_of(context: &Context, start: &str, name: &str, parameters: &str, returns: &str) -> Vec<Row> {
    let rows = rows();
    let mut pending = VecDeque::from([start.to_string()]);
    let mut seen = HashSet::new();
    let mut found: Vec<Row> = Vec::new();
    while let Some(class) = pending.pop_front() {
        if !seen.insert(class.clone()) {
            continue;
        }
        if let Some(listed) = rows.get(&(class.clone(), name.to_string(), parameters.to_string())) {
            if listed.is_empty() {
                return found;
            }
            if class != start && listed.iter().all(|row| row.exact) {
                continue;
            }
            let listed: Vec<&Row> = listed
                .iter()
                .filter(|row| row.returns.as_deref().is_none_or(|kind| kind == returns))
                .filter(|row| !row.seen || context.resolver.index.get_seen(&class).is_some())
                .collect();
            for row in listed.into_iter().filter(|row| !row.exact || class == start) {
                if found.iter().all(|known| known.pattern != row.pattern) {
                    found.push(row.clone());
                }
            }
        }
        if let Some(info) = context.resolver.index.get_seen(&class) {
            pending.extend(info.superclass.iter().cloned());
            pending.extend(info.interfaces.iter().cloned());
        }
    }
    found
}

/// Whether a call writes a log message with the objects it takes, which leaves them as they were. Any other call without
/// a table row makes its mutable arguments unknown, a log call that takes no object (a throwable, a marker) too.
pub fn only_logs(context: &Context, start: &str, name: &str, parameters: &str, returns: &str) -> bool {
    parameters
        .split(',')
        .any(|kind| matches!(kind, "java.lang.Object" | "java.lang.Object[]"))
        && rows_of(context, start, name, parameters, returns)
            .iter()
            .any(|row| row.pattern == "CRLF_INJECTION_LOGS")
}

/// The class a call names in the compiled code.
fn owner(context: &Context, node: Node, own: &str, call: &Call) -> String {
    let named = crate::java::spotbugs::calls::owner(context, node, own);
    let fallback = match &call.receiver {
        Type::Class(..) => call.receiver.erased().name(),
        _ => call.declaring.clone(),
    };
    let anonymous = children(node).iter().any(|part| part.kind() == "class_body");
    let named = if anonymous {
        call.declaring.clone()
    } else {
        named.unwrap_or(fallback)
    };
    if node.kind() == "explicit_constructor_invocation"
        && node
            .child_by_field_name("constructor")
            .is_some_and(|word| word.kind() == "this")
    {
        return own.to_string();
    }
    named
}

fn descriptor(context: &Context, kind: &Type) -> String {
    match kind.erased() {
        Type::Array(element) => format!("[{}", descriptor(context, &element)),
        Type::Primitive(name) => match name {
            "int" => "I",
            "long" => "J",
            "boolean" => "Z",
            "byte" => "B",
            "char" => "C",
            "short" => "S",
            "float" => "F",
            "double" => "D",
            _ => "V",
        }
        .to_string(),
        Type::Class(name, _) => format!("L{};", names::binary(context, &name).replace('.', "/")),
        _ => "Ljava/lang/Object;".to_string(),
    }
}

/// Whether javac gives the constructors of a class of the file parameters the source does not show (the instance
/// around an inner class, the values a local class captures): such a constructor matches no row.
fn hidden_parameters(context: &Context, class: &str) -> bool {
    context.classes.get(class).is_some_and(|declaration| {
        crate::java::javac::instance_around(context.resolver, *declaration).is_some()
            || crate::java::javac::declared_locally(*declaration)
    })
}

/// The sinks a call, `new` or `this(...)`/`super(...)` is, one per pattern. An anonymous class's `new` is the call
/// of the superclass constructor that javac writes in the anonymous class's constructor.
pub fn sinks(context: &Context, node: Node, own: &str) -> Vec<Sink> {
    sink_rows(context, node, own).unwrap_or_default()
}

fn sink_rows(context: &Context, node: Node, own: &str) -> Option<Vec<Sink>> {
    let call = match node.kind() {
        "method_invocation" => context.resolver.resolve_call(node)?,
        "object_creation_expression" => context.resolver.resolve_constructor(node)?,
        "explicit_constructor_invocation" => context.resolver.resolve_delegation(node)?,
        _ => return None,
    };
    if node.kind() == "object_creation_expression" && hidden_parameters(context, &call.declaring) {
        return None;
    }
    let parameters: Vec<String> = call.method.parameters.iter().map(|kind| kind.erased().name()).collect();
    let name = if node.kind() == "method_invocation" {
        call.method.name.clone()
    } else {
        "<init>".to_string()
    };
    let class = owner(context, node, own, &call);
    let returns = if name == "<init>" {
        "void".to_string()
    } else {
        call.method.returns.erased().name()
    };
    let listed = rows_of(context, &class, &name, &parameters.join(","), &returns);
    if listed.is_empty() {
        return None;
    }
    let given: String = call
        .method
        .parameters
        .iter()
        .map(|kind| descriptor(context, kind))
        .collect();
    let returned = if name == "<init>" {
        "V".to_string()
    } else {
        descriptor(context, &call.method.returns)
    };
    let named = format!(
        "{}.{name}({given}){returned}",
        names::binary(context, &class).replace('.', "/")
    );
    Some(
        listed
            .into_iter()
            .map(
                |Row {
                     pattern,
                     positions,
                     receiver,
                     header,
                     markup,
                     ..
                 }| Sink {
                    pattern,
                    positions,
                    receiver,
                    header,
                    markup,
                    appended: false,
                    named: named.clone(),
                },
            )
            .collect(),
    )
}

/// Whether only the calls made in classes that hold a servlet response raise a finding of the pattern that waits
/// for its callers.
pub fn answering(pattern: &str) -> bool {
    pattern == "XSS_SERVLET"
}

/// Whether a pattern's sinks take a value with these tags as safe. Response splitting takes out either line break, a
/// log line and a mail header need both taken out.
pub fn cleaned(pattern: &str, tags: u8) -> bool {
    match pattern {
        "XSS_SERVLET" | "XSS_JSP_PRINT" => tags & super::XSS != 0,
        "HTTP_RESPONSE_SPLITTING" => tags & super::CRLF != 0,
        "CRLF_INJECTION_LOGS" | "SMTP_HEADER_INJECTION" => tags & super::CRLF == super::CRLF,
        "HTTP_PARAMETER_POLLUTION" => tags & super::URL != 0,
        _ => false,
    }
}

/// The patterns that take the same values as cleaned and count the calls of the same classes share what the calls of
/// the run hand each parameter: the name of the pattern for one with rules of its own, an empty name for the rest.
pub fn group(pattern: &'static str) -> &'static str {
    if answering(pattern) || cleaned(pattern, u8::MAX) {
        pattern
    } else {
        ""
    }
}

/// Patterns reported only for a value the taint model marks as input (request data and its other sources,
/// `Level::Input` included). FindSecBugs reports
/// an unknown origin (a parameter, field or configuration value) at medium priority too, and most such findings
/// are directories and endpoints from configuration; the engine leaves them out (#3805).
const INPUT_ONLY: &[&str] = &["PATH_TRAVERSAL_IN", "URLCONNECTION_SSRF_FD"];

/// The priority FindSecBugs gives a pattern's finding for a value of a level; `None` for one it reports below the
/// medium threshold nitpicker runs at. Response splitting, format strings and session attribute names report a tainted
/// value at 2 and an unknown one at 3. So does log forging, whose low priority findings nitpicker keeps: the preset
/// drops those whose source shows no request input. A logged parameter that the calls of the run hand only safe values
/// is still a low priority finding.
pub fn priority(pattern: &str, level: super::Level) -> Option<u8> {
    let logs = pattern == "CRLF_INJECTION_LOGS";
    let lower = matches!(
        pattern,
        "HTTP_RESPONSE_SPLITTING" | "FORMAT_STRING_MANIPULATION" | "TRUST_BOUNDARY_VIOLATION"
    );
    let base = match level {
        super::Level::Tainted if pattern == markup::PATTERN => 2,
        super::Level::Tainted => 1,
        super::Level::Input if logs => 1,
        super::Level::Unknown if INPUT_ONLY.contains(&pattern) && crate::java::spotbugs::hardened() => return None,
        super::Level::Unknown | super::Level::Input => 2,
        super::Level::Safe if logs => return Some(3),
        super::Level::Safe => return None,
    };
    Some(base + u8::from(logs || lower)).filter(|priority| *priority <= if logs { 3 } else { 2 })
}

/// Whether the header a call sets is the one the pattern is about, in any case: the constant `Location` for a
/// redirect, `Access-Control-Allow-Origin` for an open origin. A name that is another constant, or not a constant at
/// all, makes no finding.
pub fn header_named(context: &Context, node: Node, pattern: &str) -> bool {
    let wanted = match pattern {
        CORS => "access-control-allow-origin",
        _ => "location",
    };
    let first = node
        .child_by_field_name("arguments")
        .map(crate::engine::source::named_children)
        .and_then(|arguments| arguments.into_iter().find(|part| !part.kind().ends_with("comment")));
    first.is_some_and(|name| {
        matches!(
            crate::java::spotbugs::crypto::values::held(context, name),
            crate::java::spotbugs::crypto::values::Held::Text(text) if text.eq_ignore_ascii_case(wanted)
        )
    })
}

/// The finding's message, as FindSecBugs words it for the pattern.
pub fn message(pattern: &str, named: &str, label: &str) -> String {
    match pattern {
        "PATH_TRAVERSAL_IN" => {
            format!("This API ({named}) reads a file whose location might be specified by user input")
        }
        "PATH_TRAVERSAL_OUT" => {
            format!("This API ({named}) writes to a file whose location might be specified by user input")
        }
        "SQL_INJECTION_JDBC" => format!("This use of {named} can be vulnerable to SQL injection (with JDBC)"),
        "SQL_INJECTION_SPRING_JDBC" => {
            format!("This use of {named} can be vulnerable to SQL injection (with Spring JDBC)")
        }
        "SQL_INJECTION_JPA" => format!("This use of {named} can be vulnerable to SQL/JPQL injection (with JPA)"),
        "SQL_INJECTION" => format!("This use of {named} can be vulnerable to SQL injection"),
        "SQL_INJECTION_HIBERNATE" => {
            format!("This use of {named} can be vulnerable to SQL/HQL injection (with Hibernate)")
        }
        "SQL_INJECTION_JDO" => format!("This use of {named} can be vulnerable to SQL/JDOQL injection (with JDO)"),
        "SQL_INJECTION_TURBINE" => format!("This use of {named} can be vulnerable to SQL injection (with Turbine)"),
        "SQL_INJECTION_VERTX" => {
            format!("This use of {named} can be vulnerable to SQL injection (with Vert.x Sql Client)")
        }
        "SCALA_SQL_INJECTION_SLICK" => format!("This use of {named} can be vulnerable to SQL injection (with Slick)"),
        "SCALA_SQL_INJECTION_ANORM" => format!("This use of {named} can be vulnerable to SQL injection (with Anorm)"),
        "COMMAND_INJECTION" => format!("This usage of {named} can be vulnerable to Command Injection"),
        "SCALA_PATH_TRAVERSAL_IN" => {
            format!("This Scala API ({named}) reads a file whose location might be specified by user input")
        }
        "SCALA_COMMAND_INJECTION" => "The command execution could be vulnerable to injection".to_string(),
        "UNVALIDATED_REDIRECT" => {
            "The following redirection could be used by an attacker to redirect users to a phishing website."
                .to_string()
        }
        "URLCONNECTION_SSRF_FD" => {
            "This web server request could be used by an attacker to expose internal services and filesystem."
                .to_string()
        }
        "XSS_SERVLET" => format!("This use of {named} could be vulnerable to XSS in the Servlet"),
        "XSS_JSP_PRINT" => "Potential XSS in JSP".to_string(),
        "REQUESTDISPATCHER_FILE_DISCLOSURE" => {
            "RequestDispatcher populated with user controlled parameters".to_string()
        }
        "HTTP_RESPONSE_SPLITTING" => {
            format!("This use of {named} might be used to include CRLF characters into HTTP headers")
        }
        "CRLF_INJECTION_LOGS" => {
            format!("This use of {named} might be used to include CRLF characters into log messages")
        }
        "XPATH_INJECTION" => format!("This use of {named} can be vulnerable to XPath Injection"),
        "SPEL_INJECTION" => {
            format!("This use of {named} could be vulnerable to code injection (Spring Expression)")
        }
        "EL_INJECTION" => {
            format!("This use of {named} could be vulnerable to code injection (Expression Language)")
        }
        "OGNL_INJECTION" => "Potential code injection when using OGNL expression".to_string(),
        "SCALA_XSS_MVC_API" => "A MVC result with this content-type could be vulnerable to XSS".to_string(),
        "SEAM_LOG_INJECTION" => "Potential code injection in Seam logging call".to_string(),
        "SCRIPT_ENGINE_INJECTION" => format!("This use of {named} can be vulnerable to code injection"),
        "EXTERNAL_CONFIG_CONTROL" => format!("This use of {named} might be used to control configuration externally"),
        "SMTP_HEADER_INJECTION" => {
            "Possible injection that can lead to Source spoofing, header override and email body injection.".to_string()
        }
        "HTTP_PARAMETER_POLLUTION" => "Concatenating user-controlled input into a URL".to_string(),
        "BEAN_PROPERTY_INJECTION" => "JavaBeans property name populated with user controlled parameters".to_string(),
        "SPRING_FILE_DISCLOSURE" => "ModelAndView populated with user controlled parameters".to_string(),
        "STRUTS_FILE_DISCLOSURE" => "ActionForward populated with user controlled parameters".to_string(),
        "FORMAT_STRING_MANIPULATION" => "Format string argument allowing user controlled parameters".to_string(),
        CORS => "The program defines an overly permissive Cross-Origin Resource Sharing (CORS) policy".to_string(),
        markup::PATTERN => format!("{named} is potentially injected into an XML string in method {label}."),
        "TRUST_BOUNDARY_VIOLATION" => {
            "The application mixes trusted and untrusted data in session attributes.".to_string()
        }
        _ => format!("This use of {named} can be vulnerable to LDAP injection"),
    }
}
