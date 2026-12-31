//! Where a finding of a PMD rule is reported, what it says and whether the ruleset drops it.
use crate::java::pmd::tree::Value;
use crate::java::pmd::xpath::eval::{Focus, Machine};
use crate::java::pmd::xpath::parse::Expr;
use crate::java::pmd::xpath::value::{Env, Item};

/// The line and column PMD reports a node at.
pub fn reported_at(machine: &Machine, node: u32) -> (usize, usize) {
    let whole = |key: &str| match machine.tree.attribute(machine.file, node, key) {
        Some(Value::Whole(whole)) => whole as usize,
        _ => 0,
    };
    (whole("BeginLine"), whole("BeginColumn"))
}

/// Whether `violationSuppressXPath` drops a finding on `item`. PMD drops the finding as well when the query fails
/// (it records a processing error and keeps the rule's other findings), so a failure counts as a hit here:
/// an error, or an item that is not a node (`string(...) = 'x'` is a boolean, which PMD refuses).
pub fn dropped_by(machine: &Machine, suppress: &Expr, item: &Item, trouble: &mut Option<String>) -> bool {
    let selected = machine.eval(suppress, &Focus::on(item), &mut Env::default());
    let failure = machine.trouble.borrow_mut().take().or_else(|| {
        selected
            .items()
            .iter()
            .any(|selected| !matches!(selected, Item::Doc | Item::Node(_) | Item::Attr(..)))
            .then(|| "XPath rule expression returned a non-node".to_string())
    });
    let dropped = failure.is_some() || !selected.items().is_empty();
    if let Some(failure) = failure {
        trouble.get_or_insert(format!("violationSuppressXPath: {failure}"));
    }
    dropped
}

/// A rule message as PMD prints it: `java.text.MessageFormat` reads it with the image of the node as its one
/// argument, so `{0}` is the image, a lone `'` starts or ends literal text and `''` is one `'`.
pub fn formatted(pattern: &str, image: Option<&str>) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut literal = false;
    let mut rest = pattern;
    while let Some(next) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("''") {
            out.push('\'');
            rest = after;
        } else if next == '\'' {
            literal = !literal;
            rest = &rest[1..];
        } else if let Some(after) = rest.strip_prefix("{0}").filter(|_| !literal) {
            out.push_str(image.unwrap_or("null"));
            rest = after;
        } else {
            out.push(next);
            rest = &rest[next.len_utf8()..];
        }
    }
    out
}
