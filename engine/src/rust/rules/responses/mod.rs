mod envelope;
mod loose;
mod origin;
mod target;
#[cfg(test)]
mod tests;

use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::crates::model_of;
use crate::rust::rules::per_item::shape::deferred::skipped_file;
use crate::rust::rules::support::{View, arguments, callee, in_test, receiver, report};

const ID: &str = "no-unchecked-response-json";

pub struct UncheckedResponseJson;

impl FileRule for UncheckedResponseJson {
    fn id(&self) -> &'static str {
        ID
    }

    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if !file.text.contains(".json") || skipped_file(file) || model_of(file).dependency("reqwest").is_none() {
            return;
        }
        let view = View::of(file);
        for call in view.all().filter(|node| view.kind(*node) == "call_expression") {
            if callee(&view, call) != Some("json") || !arguments(&view, call).is_empty() || in_test(&view, call) {
                continue;
            }
            if !receiver(&view, call).is_some_and(|node| origin::unchecked(&view, node)) {
                continue;
            }
            let Some(target) = target::of(&view, call) else {
                continue;
            };
            if !envelope::success_only(&view, target) && !loose::read_without_error(&view, target, call) {
                continue;
            }
            let message = format!(
                "`{}` is decoded before the HTTP status is checked: `send()` succeeds on a 4xx or 5xx answer, so the \
                 error answer fails here as a decode error, or reads as empty fields, and the status is lost. Call \
                 `.error_for_status()?` first, or check `.status()`.",
                view.text(target)
            );
            report(&view, decode_name(&view, call), ID, message, out);
        }
    }
}

fn decode_name(view: &View, call: u32) -> u32 {
    let Some(function) = view.field(call, "function") else {
        return call;
    };
    let access = view.field(function, "function").unwrap_or(function);
    view.field(access, "field").unwrap_or(call)
}
