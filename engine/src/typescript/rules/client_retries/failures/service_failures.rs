//! The failures a client repeats by itself, and what one comparison, search or name says about each of them.
use super::failure_values::{STATUS_NAME, describes_failure, is_client_error, is_status, last_name};
use super::read_names::names_read_by;
use crate::typescript::rules::client_retries::File;
use crate::typescript::rules::client_retries::built_clients::is_empty_value;
use crate::typescript::rules::patterns::syntax::resolve_constant;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::writes::syntax::{member_name, unwrapped};
use regex::Regex;
use std::sync::LazyLock;

pub struct Failure {
    pub status: Option<f64>,
    text: Option<Regex>,
}

enum Literal {
    Number(f64),
    Text(String),
}

const RATE: &str = r"(?i)rate[ _.?-]*limit|throttl|too[ _.?-]*many[ _.?-]*re|(?:^|[^0-9])429(?:[^0-9]|$)";
const INTERNAL: &str = r"(?i)internal[ _-]?server|server[ _-]?error|5xx|(?:^|[^0-9])500(?:[^0-9]|$)";
const GATEWAY: &str = r"(?i)bad[ _-]?gateway|5xx|(?:^|[^0-9])502(?:[^0-9]|$)";
const UNAVAILABLE: &str = r"(?i)service[ _-]?unavailable|overloaded|5xx|(?:^|[^0-9])503(?:[^0-9]|$)";
const TIMEOUT: &str = r"(?i)gateway[ _-]?time|5xx|(?:^|[^0-9])504(?:[^0-9]|$)";
const OVERLOADED: &str = r"(?i)overloaded|5xx|(?:^|[^0-9])529(?:[^0-9]|$)";

pub static OVERLOADS: LazyLock<Vec<Failure>> = LazyLock::new(|| {
    let known = [
        (429.0, RATE),
        (500.0, INTERNAL),
        (502.0, GATEWAY),
        (503.0, UNAVAILABLE),
        (504.0, TIMEOUT),
        (529.0, OVERLOADED),
    ];
    let failure = |(status, text)| Failure {
        status: Some(status),
        text: Some(Regex::new(text).expect("pattern")),
    };
    known.into_iter().map(failure).collect()
});
pub static OTHER_FAILURE: Failure = Failure {
    status: None,
    text: None,
};
static NEGATED: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)not|non|isnt|never").expect("pattern"));
static SERVICE_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new("API|Service|OpenAI|Anthropic").expect("pattern"));
static SERVICE_ERROR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:API|OpenAI|Anthropic|[A-Za-z0-9_]*Service)(?:Error|Exception)$").expect("pattern")
});
static WAITS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)conflict|in[ _-]?use|not[ _-]?found|cancell?ed|dependency").expect("pattern"));

const ANY_ERROR: [&str; 2] = ["Error", "Object"];
const BUILT_IN: [&str; 7] = [
    "SyntaxError",
    "TypeError",
    "RangeError",
    "ReferenceError",
    "URIError",
    "EvalError",
    "AggregateError",
];
const SERVER_ERROR: &str = "InternalServerError";
const FIRST_SERVER_STATUS: f64 = 500.0;
const SEARCHES: [&str; 7] = ["endsWith", "has", "includes", "match", "some", "startsWith", "test"];
const ALWAYS_THERE: [&str; 5] = ["$metadata", "error", "message", "name", "response"];
const MAX_NESTING: usize = 3;

impl Failure {
    fn reads(&self, text: &str) -> bool {
        self.text.as_ref().is_some_and(|pattern| pattern.is_match(text))
    }

    fn matches(&self, literal: &Literal) -> bool {
        match literal {
            Literal::Number(number) => self.status == Some(*number),
            Literal::Text(text) => self.reads(text),
        }
    }
}

fn raw_of(quasi: Node) -> Option<Literal> {
    let Value::Node(index) = quasi.get("value") else {
        return None;
    };
    quasi
        .view
        .at(index)
        .text("raw")
        .map(|raw| Literal::Text(raw.into_owned()))
}

fn literals_of<'v>(file: &File<'_, '_, 'v>, node: Node<'v>, nesting: usize) -> Vec<Literal> {
    if nesting > MAX_NESTING {
        return Vec::new();
    }
    let value = resolve_constant(file.scopes, unwrapped(node));
    match value.kind() {
        "Literal" => match value.get("value") {
            Value::Number(number) => vec![Literal::Number(number)],
            Value::Bool(_) => Vec::new(),
            _ => {
                let raw = value.text("raw").filter(|raw| raw != "null");
                raw.map(|raw| Literal::Text(raw.into_owned())).into_iter().collect()
            }
        },
        "TemplateLiteral" if value.nodes("expressions").is_empty() => {
            value.nodes("quasis").into_iter().filter_map(raw_of).collect()
        }
        "ArrayExpression" => value
            .nodes("elements")
            .into_iter()
            .flat_map(|element| literals_of(file, element, nesting + 1))
            .collect(),
        "NewExpression" => {
            let set = value
                .node("callee")
                .is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("Set"));
            let first = value.nodes("arguments").first().copied().filter(|_| set);
            first
                .map(|first| literals_of(file, first, nesting + 1))
                .unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

pub fn named_verdict(node: Node, failure: &Failure) -> Option<bool> {
    let name =
        last_name(node).filter(|name| !NEGATED.is_match(name) && OVERLOADS.iter().any(|known| known.reads(name)))?;
    Some(failure.reads(&name))
}

fn instance_verdict(file: &File, node: Node, failure: &Failure) -> Option<bool> {
    let class = node.node("right")?;
    let name = last_name(class).unwrap_or_default();
    if ANY_ERROR.contains(&name.as_str()) {
        return Some(true);
    }
    if BUILT_IN.contains(&name.as_str()) {
        return Some(false);
    }
    if !is_client_error(file, class) {
        return None;
    }
    if name == SERVER_ERROR {
        return Some(failure.status.is_some_and(|status| status >= FIRST_SERVER_STATUS));
    }
    Some(if SERVICE_ERROR.is_match(&name) {
        failure.status.is_some()
    } else {
        failure.reads(&name)
    })
}

/// Whether one of the literals names the failure; `None` when the value is not known to hold its status or text.
fn literal_match<'v>(
    file: &File<'_, '_, 'v>,
    value: Node<'v>,
    literals: &[Literal],
    failure: &Failure,
) -> Option<bool> {
    let is_read = |literal: &Literal| match literal {
        Literal::Number(_) => is_status(file, value),
        Literal::Text(text) => {
            OVERLOADS.iter().any(|known| known.reads(text))
                || (!SERVICE_NAME.is_match(text) && !text.starts_with('/') && describes_failure(file, value))
        }
    };
    let known = !literals.is_empty() && literals.iter().all(is_read);
    known.then(|| literals.iter().any(|each| failure.matches(each)))
}

pub fn equals<'v>(file: &File<'_, '_, 'v>, value: Node<'v>, literal: Node<'v>, failure: &Failure) -> Option<bool> {
    if is_empty_value(literal) {
        return Some(false);
    }
    if value.is("UnaryExpression") && value.text("operator").as_deref() == Some("typeof") {
        let kind = literal
            .text("value")
            .filter(|_| literal.is("Literal") && matches!(literal.get("value"), Value::Text(..)));
        let kind = kind.as_deref();
        return Some(kind == Some("object") || (kind == Some("number") && failure.status.is_some()));
    }
    literal_match(file, value, &literals_of(file, literal, 0), failure)
}

fn compares(status: Option<f64>, operator: &str, limit: f64) -> bool {
    let Some(status) = status else { return false };
    match operator {
        "<" => status < limit,
        "<=" => status <= limit,
        ">" => status > limit,
        _ => status >= limit,
    }
}

fn first_number<'v>(file: &File<'_, '_, 'v>, node: Node<'v>) -> Option<f64> {
    match literals_of(file, node, 0).first() {
        Some(Literal::Number(number)) => Some(*number),
        _ => None,
    }
}

pub fn comparison_verdict<'v>(file: &File<'_, '_, 'v>, node: Node<'v>, failure: &Failure) -> Option<bool> {
    let (left, right) = (node.node("left")?, node.node("right")?);
    let operator = node.text("operator")?;
    let flipped = match operator.as_ref() {
        "in" => return Some(true),
        "instanceof" => return instance_verdict(file, node, failure),
        "==" | "===" | "!=" | "!==" => {
            let equal = equals(file, left, right, failure).or_else(|| equals(file, right, left, failure))?;
            return Some(equal != operator.starts_with('!'));
        }
        "<" => ">",
        "<=" => ">=",
        ">" => "<",
        ">=" => "<=",
        _ => return None,
    };
    if let Some(limit) = first_number(file, right).filter(|_| is_status(file, left)) {
        return Some(compares(failure.status, &operator, limit));
    }
    let limit = first_number(file, left).filter(|_| is_status(file, right))?;
    Some(compares(failure.status, flipped, limit))
}

pub fn search_verdict<'v>(file: &File<'_, '_, 'v>, call: Node<'v>, failure: &Failure) -> Option<bool> {
    let callee = unwrapped(call.node("callee")?);
    let searches =
        callee.is("MemberExpression") && member_name(callee).is_some_and(|name| SEARCHES.contains(&name.as_str()));
    if !searches {
        return named_verdict(callee, failure);
    }
    let object = callee.node("object")?;
    let sides: Vec<_> = std::iter::once(object).chain(call.nodes("arguments")).collect();
    let literals: Vec<_> = sides.iter().flat_map(|each| literals_of(file, *each, 0)).collect();
    let read = sides.iter().find(|each| literals_of(file, **each, 0).is_empty());
    match read.filter(|_| !literals.is_empty()) {
        Some(read) => literal_match(file, *read, &literals, failure),
        None => named_verdict(object, failure),
    }
}

pub fn presence_verdict(node: Node, failure: &Failure) -> Option<bool> {
    let name = last_name(node).unwrap_or_default();
    if ALWAYS_THERE.contains(&name.as_str()) {
        return Some(true);
    }
    if STATUS_NAME.is_match(&name) {
        Some(failure.status.is_some())
    } else {
        named_verdict(node, failure)
    }
}

/// Whether the retry also names a failure that ends when something else is ready, which no AWS client repeats.
pub fn waits_for_resource<'v>(file: &File<'_, '_, 'v>, root: Node<'v>) -> bool {
    let constants = names_read_by(root).map(|name| resolve_constant(file.scopes, name));
    let waits = |node: Node| match node.kind() {
        "Literal" => node.text("raw").is_some_and(|raw| WAITS.is_match(&raw)),
        "Identifier" => node.name().is_some_and(|name| WAITS.is_match(&name)),
        _ => false,
    };
    std::iter::once(root)
        .chain(constants)
        .any(|root| root.descendants().into_iter().any(waits))
}
