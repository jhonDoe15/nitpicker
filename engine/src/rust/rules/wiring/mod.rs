//! `no-bypassed-collaborator` (#5058): a type that is given a clock or an HTTP client and still calls the ambient
//! one. The field and the call are both in one file, so each file answers for itself.
pub(in crate::rust::rules) mod fields;
#[cfg(test)]
mod tests;
mod timing;

use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::serde::model::Serde;
use crate::rust::rules::support::{View, calls, in_test, outer_function, report};
use fields::{Given, Kind, has_self};

pub const ID: &str = "no-bypassed-collaborator";

pub struct BypassedCollaborator;

/// The kind of collaborator a call makes or reads on its own.
fn ambient(view: &View, imports: &Serde, call: u32) -> Option<(Kind, String)> {
    let function = view.field(call, "function")?;
    let written = view.text(function);
    let full = imports.full(written).unwrap_or_else(|| written.to_string());
    let kind = match written.trim_start_matches("::") {
        "Utc::now"
        | "chrono::Utc::now"
        | "chrono::offset::Utc::now"
        | "Local::now"
        | "chrono::Local::now"
        | "SystemTime::now"
        | "std::time::SystemTime::now"
        | "OffsetDateTime::now_utc"
        | "time::OffsetDateTime::now_utc" => Kind::Clock,
        _ if matches!(
            full.as_str(),
            "reqwest::Client::new" | "reqwest::Client::default" | "reqwest::get"
        ) =>
        {
            Kind::Http
        }
        _ => return None,
    };
    Some((kind, format!("{written}()")))
}

/// Whether the call's value replaces a field of `self`, as renewing a client does.
fn renews(view: &View, call: u32) -> bool {
    view.parent(call).is_some_and(|up| {
        view.kind(up) == "assignment_expression"
            && view
                .field(up, "left")
                .is_some_and(|left| view.text(left).starts_with("self."))
    })
}

fn check_struct(view: &View, imports: &Serde, given: &Given) -> Vec<Finding> {
    let measures = std::cell::LazyCell::new(|| timing::measures(view, &given.impls));
    let mut found = Vec::new();
    for (method, call) in calls_in_methods(view, given) {
        let Some((kind, used)) = ambient(view, imports, call) else {
            continue;
        };
        let Some(field) = given.fields.iter().find(|field| field.kind == kind) else {
            continue;
        };
        let elsewhere = outer_function(view, call) != Some(method) || renews(view, call) || in_test(view, call);
        if elsewhere || kind == Kind::Clock && *measures {
            continue;
        }
        let message = format!(
            "This type is given `{}` but calls `{used}` here. Use `self.{}`, so that what the caller passes in, a \
             test's fake included, also applies to this call.",
            field.name, field.name
        );
        report(view, call, ID, message, &mut found);
    }
    found
}

/// The calls in the methods of a type, each with its method.
fn calls_in_methods(view: &View, given: &Given) -> Vec<(u32, u32)> {
    let bodies = given.impls.iter().filter_map(|block| view.field(*block, "body"));
    let methods = bodies
        .flat_map(|body| view.children(body).iter().copied().collect::<Vec<u32>>())
        .filter(|item| view.kind(*item) == "function_item" && has_self(view, *item));
    methods
        .flat_map(|method| calls(view, method).into_iter().map(move |call| (method, call)))
        .collect()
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
        let imports = Serde::of(&view);
        for given in fields::given(&view, &imports) {
            out.extend(check_struct(&view, &imports, &given));
        }
    }
}
