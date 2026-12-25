//! `no-octal`: a number literal written with a leading zero and another digit.
use super::Context;
use crate::typescript::rules::support::view::Value;

const RULE: &str = "eslint/no-octal";
const MESSAGE: &str = "Octal literals should not be used.";

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    if super::options(context, RULE).is_none() {
        return;
    }
    let mut found = Vec::new();
    for node in std::iter::once(view.program()).chain(view.program().subtree()) {
        let raw = node.text("raw");
        let octal = raw.as_deref().is_some_and(|raw| {
            raw.as_bytes().first() == Some(&b'0') && raw.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
        });
        if node.is("Literal") && matches!(node.get("value"), Value::Number(_)) && octal {
            found.push((node.start(), node.end()));
        }
    }
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
