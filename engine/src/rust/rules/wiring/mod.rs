//! `no-bypassed-collaborator` (#5058): a type that is given a clock or an HTTP client and still calls the ambient
//! one. The field and the call are both in one file, so each file answers for itself.
mod fields;
#[cfg(test)]
mod tests;
mod timing;

use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::support::{View, calls, in_test, report};
use fields::{Given, Kind};

pub const ID: &str = "no-bypassed-collaborator";

pub struct BypassedCollaborator;

fn has_self(view: &View, function: u32) -> bool {
    view.field(function, "parameters").is_some_and(|list| view.children(list).iter().any(|part| view.kind(*part) == "self_parameter"))
}

/// The kind of collaborator a call makes or reads on its own.
fn ambient(view: &View, call: u32) -> Option<(Kind, String)> {
    let function = view.field(call, "function")?;
    let written = view.text(function);
    let path = written.trim_start_matches("::");
    let kind = match path {
        "Utc::now" | "chrono::Utc::now" | "Local::now" | "chrono::Local::now" | "SystemTime::now" | "std::time::SystemTime::now"
        | "OffsetDateTime::now_utc" | "time::OffsetDateTime::now_utc" => Kind::Clock,
        "reqwest::Client::new" | "reqwest::Client::default" | "reqwest::get" => Kind::Http,
        "Client::new" | "Client::default" if fields::imports(view, "reqwest", "Client") => Kind::Http,
        _ => return None,
    };
    Some((kind, format!("{written}()")))
}

fn check_struct(view: &View, given: &Given, out: &mut Vec<Finding>) {
    let mut measures = None;
    for block in &given.impls {
        let Some(body) = view.field(*block, "body") else { continue };
        for method in view.children(body).iter().copied().filter(|item| view.kind(*item) == "function_item" && has_self(view, *item)) {
            for call in calls(view, method) {
                let Some((kind, used)) = ambient(view, call) else { continue };
                let Some(field) = given.fields.iter().find(|field| field.kind == kind) else { continue };
                if in_test(view, call) || kind == Kind::Clock && *measures.get_or_insert_with(|| timing::measures(view, &given.impls)) {
                    continue;
                }
                let message = format!(
                    "This type is given `{}` but calls `{used}` here. Use `self.{}`, so that what the caller passes in, a test's fake included, also applies to this call.",
                    field.name, field.name
                );
                report(view, call, ID, message, out);
            }
        }
    }
}

impl FileRule for BypassedCollaborator {
    fn id(&self) -> &'static str {
        ID
    }
    fn check(&self, file: &SourceFile, out: &mut Vec<Finding>) {
        if !["now", "reqwest"].iter().any(|word| file.text.contains(word)) {
            return;
        }
        let view = View::of(file);
        for given in fields::given(&view) {
            check_struct(&view, &given, out);
        }
    }
}
