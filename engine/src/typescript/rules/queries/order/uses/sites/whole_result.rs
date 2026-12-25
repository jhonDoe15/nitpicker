//! `sites/whole-result.mts`: a check on the way to a use left fewer rows than the query asked for, so that these are
//! all rows it could give.
use crate::typescript::rules::queries::order::uses::later_references;
use crate::typescript::rules::security_values::{member_name, resolve_constant, unwrapped};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_checks::fixed_sleep::numbers::constant_number;
use crate::typescript::rules::transactions::branches::ends_in_exit;
use regex::Regex;
use std::sync::LazyLock;

const COUNTS: [&str; 2] = ["length", "rowCount"];

static LIMIT: LazyLock<Regex> = LazyLock::new(|| {
    let s = r"\t\n\x0B\x0C\r\p{Z}\x{FEFF}";
    Regex::new(&format!("(?i)(?-u:\\b)limit[{s}]+([0-9]+)[{s};]*[`'\"]$")).expect("pattern")
});
static DISTINCT_ON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)distinct[\t\n\x0B\x0C\r\p{Z}\x{FEFF}]+on(?-u:\b)").expect("pattern"));

/// A number, or a number more than a value that is not known.
#[derive(PartialEq)]
struct Amount {
    base: String,
    offset: f64,
}

/// The number of rows a query asks for, and where that is written.
pub struct Cap {
    limit: Amount,
    end: u32,
}

/// The node that names the rows, and what the query asked for.
#[derive(Clone, Copy)]
pub struct Subject<'c, 's> {
    pub rows: Node<'s>,
    pub cap: &'c Cap,
}

/// A test, and how it went on the way to a use.
type Known<'s> = (Node<'s>, bool);

/// What a comparison of the number of rows says: how much more than the other side it is at most, or that both differ.
enum Bound {
    Most(f64),
    Not,
}

fn resolved<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Node<'s> {
    unwrapped(resolve_constant(scopes, Some(node)).unwrap_or(node))
}

/// `lastChange`: where a variable was given another value last before this use.
fn last_change<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> u32 {
    let references = if node.is("Identifier") {
        later_references(scopes, node)
    } else {
        Vec::new()
    };
    let changes = references
        .iter()
        .filter(|reference| reference.write)
        .map(|reference| reference.identifier.start());
    changes.filter(|position| *position < node.start()).max().unwrap_or(0)
}

fn base_of<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> String {
    let target = resolved(scopes, node);
    let named = target.is("Identifier") || target.is("MemberExpression");
    if named {
        format!("{}@{}", scopes.source(target), last_change(scopes, target))
    } else {
        target.start().to_string()
    }
}

fn amount_of<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Amount {
    if let Some(offset) = constant_number(scopes, Some(node)) {
        return Amount {
            base: String::new(),
            offset,
        };
    }
    let target = resolved(scopes, node);
    let sum =
        Some(target).filter(|target| target.is("BinaryExpression") && target.text("operator").as_deref() == Some("+"));
    let added = sum.and_then(|sum| sum.node("left").zip(constant_number(scopes, sum.node("right"))));
    match added {
        Some((left, offset)) => Amount {
            base: base_of(scopes, left),
            offset,
        },
        None => Amount {
            base: base_of(scopes, target),
            offset: 0.0,
        },
    }
}

impl Cap {
    /// `asksForNone`.
    pub fn is_none(&self) -> bool {
        self.limit.base.is_empty() && self.limit.offset == 0.0
    }

    /// `capOf`.
    pub fn of<'s>(scopes: &Scopes<'_, 's>, limit: Node<'s>) -> Cap {
        Cap {
            limit: amount_of(scopes, limit),
            end: limit.end(),
        }
    }

    /// `capOfText`: the number in an SQL text that ends with its limit.
    pub fn of_text(source: &str, text: Node) -> Option<Cap> {
        let size = LIMIT.captures(source).filter(|_| !DISTINCT_ON.is_match(source))?[1]
            .parse::<f64>()
            .ok()?;
        Some(Cap {
            limit: Amount {
                base: String::new(),
                offset: size,
            },
            end: text.end(),
        })
    }
}

fn is_count_of<'s>(scopes: &Scopes<'_, 's>, subject: Subject<'_, 's>, node: Node<'s>) -> bool {
    let target = resolved(scopes, node);
    let counts =
        target.is("MemberExpression") && member_name(target).is_some_and(|name| COUNTS.contains(&name.as_str()));
    let rows = target
        .node("object")
        .map(unwrapped)
        .filter(|_| counts && target.start() > subject.cap.end);
    let same =
        |rows: Node<'s>| !rows.is("Identifier") || scopes.variable_named(rows) == scopes.variable_named(subject.rows);
    rows.is_some_and(|rows| scopes.source(rows) == scopes.source(subject.rows) && same(rows))
}

fn turned(operator: &str) -> &str {
    match operator {
        "<" => ">",
        "<=" => ">=",
        ">" => "<",
        ">=" => "<=",
        other => other,
    }
}

/// `comparisonOf`: the operator behind the number of rows, and what it is compared with.
fn comparison_of<'s>(scopes: &Scopes<'_, 's>, subject: Subject<'_, 's>, test: Node<'s>) -> Option<(String, Node<'s>)> {
    let operator = test.text("operator").filter(|_| test.is("BinaryExpression"))?;
    let (left, right) = (test.node("left")?, test.node("right")?);
    if is_count_of(scopes, subject, left) {
        return Some((operator.into_owned(), right));
    }
    is_count_of(scopes, subject, right).then(|| (turned(&operator).to_string(), left))
}

fn stays_below<'s>(scopes: &Scopes<'_, 's>, subject: Subject<'_, 's>, (test, held): Known<'s>) -> bool {
    let Some((operator, size)) = comparison_of(scopes, subject, test) else {
        return false;
    };
    let bound = match (operator.as_str(), held) {
        ("<", true) | (">=", false) => Bound::Most(-1.0),
        ("<=" | "==" | "===", true) | (">" | "!=" | "!==", false) => Bound::Most(0.0),
        ("!=" | "!==", true) | ("==" | "===", false) => Bound::Not,
        _ => return false,
    };
    let (size, limit) = (amount_of(scopes, size), &subject.cap.limit);
    size.base == limit.base
        && match bound {
            Bound::Most(more) => size.offset + more < limit.offset,
            Bound::Not => size == *limit,
        }
}

fn parts_of<'s>(scopes: &Scopes<'_, 's>, (test, held): Known<'s>) -> Vec<Known<'s>> {
    let operator = test.text("operator");
    if test.is("UnaryExpression") && operator.as_deref() == Some("!") {
        return test
            .node("argument")
            .map(|argument| (argument, !held))
            .into_iter()
            .collect();
    }
    if test.is("LogicalExpression") && operator.as_deref() == Some(if held { "&&" } else { "||" }) {
        return [test.node("left"), test.node("right")]
            .into_iter()
            .flatten()
            .map(|side| (side, held))
            .collect();
    }
    resolve_constant(scopes, Some(test))
        .filter(|value| *value != test)
        .map(|value| (value, held))
        .into_iter()
        .collect()
}

/// `afterStatement`: what is known behind an `if` whose branches leave.
fn after_statement(statement: Node) -> Vec<Known> {
    let mut known = Vec::new();
    let mut next = Some(statement);
    while let Some(current) = next.take().filter(|current| current.is("IfStatement")) {
        let Some(test) = current.node("test") else { break };
        if ends_in_exit(current.node("consequent")) {
            known.push((test, false));
            next = current.node("alternate");
        } else if ends_in_exit(current.node("alternate")) {
            known.push((test, true));
        }
    }
    known
}

fn known_inside<'s>(parent: Node<'s>, child: Node<'s>) -> Vec<Known<'s>> {
    match parent.kind() {
        "IfStatement" | "ConditionalExpression" => {
            let test = parent.node("test").filter(|test| *test != child);
            test.map(|test| (test, parent.node("consequent") == Some(child)))
                .into_iter()
                .collect()
        }
        "LogicalExpression" => {
            let operator = parent.text("operator");
            let left = parent
                .node("left")
                .filter(|_| parent.node("right") == Some(child) && operator.as_deref() != Some("??"));
            left.map(|left| (left, operator.as_deref() == Some("&&")))
                .into_iter()
                .collect()
        }
        "BlockStatement" | "Program" => parent
            .nodes("body")
            .into_iter()
            .take_while(|statement| *statement != child)
            .flat_map(after_statement)
            .collect(),
        _ => Vec::new(),
    }
}

/// `isWholeResult`.
pub fn is_whole_result<'s>(scopes: &Scopes<'_, 's>, site: Node<'s>, subject: Subject<'_, 's>) -> bool {
    let mut child = site;
    let mut known = Vec::new();
    for parent in site.ancestors() {
        known.extend(known_inside(parent, child));
        child = parent;
    }
    let mut seen = Vec::new();
    while let Some((test, held)) = known.pop() {
        let fact = (unwrapped(test), held);
        if seen.contains(&fact) {
            continue;
        }
        seen.push(fact);
        if stays_below(scopes, subject, fact) {
            return true;
        }
        known.extend(parts_of(scopes, fact));
    }
    false
}
