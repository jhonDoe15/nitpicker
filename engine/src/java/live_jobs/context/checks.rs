//! The assertions a timer surely breaks, in the forms of AssertJ and JUnit; any other form says nothing.
use crate::engine::source::{SourceFile, Up, named_children};
use crate::java::fields::Fields;
use crate::java::helpers::call_name;
use regex::Regex;
use std::sync::LazyLock;
use tree_sitter::Node;

const DESCRIBES: [&str; 3] = ["as", "describedAs", "withFailMessage"];

static UNTAKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(?:PENDING|READY|NEW|OPEN|QUEUED|WAITING|CREATED|SCHEDULED|UNSENT|UNPUBLISHED|UNPROCESSED|RETRYING)$",
    ))
    .expect("pattern")
});
static FINISHED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(?:SENT|DONE|PROCESSED|PUBLISHED|COMPLETED|COMPLETE|DELIVERED|FAILED|EXPIRED|SUCCESS|SUCCEEDED|",
        r"CANCELLED|CANCELED|FINISHED|RELEASED|EXECUTED|SETTLED|DEAD)$",
    ))
    .expect("pattern")
});
/// A constant such as `Status.PENDING` or the text `"PENDING"`.
static STATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^(?:(?:\w+\.)*([A-Z][A-Z_]*)|"([A-Z][A-Z_]*)")$"#).expect("pattern"));
static READS_STATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:get)?\w*(?:status|state)\(\)(?:\.(?:toString|name)\(\))?$").expect("pattern")
});

/// What an assertion says about its subject.
pub enum Claim<'f> {
    /// There is at least one: a count above zero, or a list with something in it.
    Some,
    /// It is in this state.
    State(&'f str),
}

pub struct Check<'t, 'f> {
    pub subject: Node<'t>,
    pub claim: Claim<'f>,
}

fn arguments(call: Node) -> Vec<Node> {
    call.field("arguments").map(named_children).unwrap_or_default()
}

fn count(file: &SourceFile, value: Node) -> Option<u64> {
    file.text_of(value).trim_end_matches(['L', 'l']).parse().ok()
}

pub fn state<'f>(file: &'f SourceFile, value: Node) -> Option<&'f str> {
    let parts = STATE.captures(file.text_of(value))?;
    parts.get(1).or(parts.get(2)).map(|name| name.as_str())
}

pub fn is_untaken(state: &str) -> bool {
    UNTAKEN.is_match(state)
}

pub fn is_finished(state: &str) -> bool {
    FINISHED.is_match(state)
}

fn equal_to<'f>(file: &'f SourceFile, subject: Node, expected: Node) -> Option<Claim<'f>> {
    if count(file, expected).is_some_and(|count| count > 0) {
        return Some(Claim::Some);
    }
    state(file, expected)
        .filter(|_| READS_STATE.is_match(file.text_of(subject)))
        .map(Claim::State)
}

/// `assertThat(subject).isEqualTo(1)`: the first thing the chain says after a description.
fn fluent<'t, 'f>(file: &'f SourceFile, base: Node<'t>) -> Option<Check<'t, 'f>> {
    let subject = *arguments(base).first()?;
    let mut verb = base.up()?;
    while DESCRIBES.contains(&call_name(file, verb)) {
        verb = verb.up()?;
    }
    let given = arguments(verb);
    let first = given.first().copied();
    let at_least = |least: u64| {
        first
            .and_then(|first| count(file, first))
            .is_some_and(|count| count >= least)
    };
    let claim = match call_name(file, verb) {
        "isEqualTo" | "isSameAs" => equal_to(file, subject, first?)?,
        "isPositive" | "isOne" | "isNotZero" | "isNotEmpty" => Claim::Some,
        "hasSize" | "isGreaterThanOrEqualTo" if at_least(1) => Claim::Some,
        "isGreaterThan" if at_least(0) => Claim::Some,
        _ => return None,
    };
    Some(Check { subject, claim })
}

/// `assertEquals(1, subject)`, in the order of JUnit or of TestNG; a message may follow, but not come first.
fn plain<'t, 'f>(file: &'f SourceFile, call: Node<'t>) -> Option<Check<'t, 'f>> {
    let given = arguments(call);
    let (first, second) = (*given.first()?, *given.get(1)?);
    if given.len() > 2 && first.kind() == "string_literal" && state(file, first).is_none() {
        return None;
    }
    let sides = [(second, first), (first, second)];
    sides
        .into_iter()
        .find_map(|(subject, expected)| equal_to(file, subject, expected).map(|claim| Check { subject, claim }))
}

pub fn read<'t, 'f>(file: &'f SourceFile, call: Node<'t>) -> Option<Check<'t, 'f>> {
    match call_name(file, call) {
        "assertThat" => fluent(file, call),
        "assertEquals" | "assertSame" => plain(file, call),
        _ => None,
    }
}
