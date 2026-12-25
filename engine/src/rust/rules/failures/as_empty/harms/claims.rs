use super::Judge;
use crate::rust::rules::support::{arguments, callee};
use crate::wording::has_word;

const CLAIMING: &[&str] = &["ok", "success", "done", "deleted", "revoked", "removed"];
const TROUBLE: &[&str] = &[
    "warning",
    "warnings",
    "partial",
    "incomplete",
    "complete",
    "degraded",
    "problem",
    "problems",
    "failed",
    "failure",
    "failures",
    "notice",
    "skipped",
    "error",
    "errors",
    "count",
    "total",
    "len",
];
const GOOD: &[&str] = &["OK", "NO_CONTENT", "ACCEPTED", "CREATED"];
const ANSWERS: &[&str] = &["Ok", "NoContent", "Accepted", "Created"];

fn says_success(text: &str) -> bool {
    let bare: String = text.split_whitespace().collect();
    CLAIMING
        .iter()
        .any(|name| bare.contains(&format!("\"{name}\":true")) || bare.contains(&format!("{name}:true")))
}

fn says_more(text: &str) -> bool {
    let is_number = |part: &str| part.starts_with(|letter: char| letter.is_ascii_digit());
    let mut values = text.split([':', '(']).skip(1).map(str::trim_start);
    has_word(text, TROUBLE) || values.any(is_number)
}

fn is_good_status(text: &str) -> bool {
    let bare: String = text.split_whitespace().collect();
    GOOD.iter().any(|name| {
        let sign = format!("StatusCode::{name}");
        let mut places = bare.match_indices(&sign).map(|(at, sign)| at + sign.len());
        places.any(|end| !bare[end..].starts_with(|next: char| next.is_alphanumeric() || next == '_'))
    }) || ANSWERS
        .iter()
        .any(|name| bare.contains(&format!("HttpResponse::{name}()")))
}

impl Judge<'_, '_> {
    fn gives(&self) -> &str {
        self.view
            .field(self.function, "return_type")
            .map_or("", |ty| self.view.text(ty))
    }

    fn gives_unit(&self) -> bool {
        let bare: String = self.gives().split_whitespace().collect();
        bare.contains("Result<()") || bare.ends_with("Result")
    }

    pub fn claims(&self, node: u32) -> bool {
        let text = self.text(node);
        let gives = self.gives();
        if gives.is_empty() || says_more(text) {
            return false;
        }
        if text == "true" {
            return true;
        }
        let is_result = gives.contains("Result");
        let is_ok = is_result && callee(self.view, node) == Some("Ok");
        let given = arguments(self.view, node).first().copied().filter(|_| is_ok);
        if given.is_some_and(|given| matches!(self.text(given), "()" | "true")) {
            return true;
        }
        let is_awaited = matches!(self.view.kind(node), "await_expression" | "call_expression") && !is_ok;
        is_awaited && self.gives_unit() && text.contains(".await") || says_success(text) || is_good_status(text)
    }
}
