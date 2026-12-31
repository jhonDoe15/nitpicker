pub mod calls;
mod libraries;
mod opaque;
mod rules;
mod state;

pub use state::{Candidate, Judge, Kind, Trust};

use crate::typescript::value_flow::{Field, Object, Origin, Shape, Value};
use std::rc::Rc;

const CLAIMS: &str = "claims:";
pub const VERIFIED: &str = "verified:";
const IGNORED: [&str; 12] = [
    "typ",
    "exp", "iat", "nbf", "jti", "kid", "header", "alg", "iss", "locale", "lang", "language",
];
/// Written only by a proxy in front of the server, or kept by the server itself.
const KEPT: [&str; 3] = ["req.session", "req.user", "req.locals"];
const NOT_THE_CALLERS: [&str; 3] = [
    "x-goog-iap-jwt-assertion",
    "x-amzn-oidc-data",
    "cf-access-jwt-assertion",
];

pub fn request() -> Value<'static> {
    Value::caller(Origin::of("req", "req"))
}

pub fn claims<'a>(id: usize) -> Value<'a> {
    Value::caller(Origin::of(&format!("{CLAIMS}{id}"), "claims"))
}

/// Which part of which decoded token an origin is: its number and the field read last.
pub fn claim(path: &str) -> Option<(usize, Option<&str>)> {
    let rest = path.strip_prefix(CLAIMS)?;
    let mut parts = rest.split('.').map(|part| part.trim_end_matches("[]"));
    let id = parts.next()?.parse().ok()?;
    Some((id, parts.next_back().filter(|part| !part.is_empty())))
}

pub fn claims_in(value: &Value) -> Vec<(usize, Option<String>)> {
    let found = value.reaching();
    let each = found.iter().filter_map(|origin| claim(&origin.path));
    each.map(|(id, field)| (id, field.map(String::from))).collect()
}

pub fn is_ignored(field: &str) -> bool {
    IGNORED.contains(&field)
}

/// The same token, however it was cut out of the request.
fn normalized(path: &str) -> String {
    let path = path.replace("[]", "").replace(".jwtpart", "");
    let kept = |part: &&str| *part != "value" && part.parse::<usize>().is_err();
    let parts: Vec<&str> = path.split('.').filter(kept).collect();
    let mut kept: Vec<&str> = Vec::new();
    for part in parts {
        let hook = part == "event" && kept == ["req"];
        if (part != "req" || kept.is_empty()) && !hook {
            kept.push(part);
        }
    }
    kept.join(".")
}

/// The parts of the request that a value holds, apart from the request as a whole.
pub fn tokens_in(value: &Value) -> Vec<String> {
    let found = value.reaching();
    let callers = found.iter().filter(|origin| {
        claim(&origin.path).is_none()
            && !origin.path.starts_with(VERIFIED)
            && !NOT_THE_CALLERS.iter().any(|one| origin.path.contains(one))
            && !KEPT
                .iter()
                .any(|one| origin.path.replace("req.req.", "req.").starts_with(one))
    });
    let mut tokens: Vec<String> = callers.map(|origin| normalized(&origin.path)).collect();
    tokens.retain(|token| token != "req" && token != "ctx");
    tokens.dedup();
    tokens
}

/// `value` with what came from decoded token `from` said to come from `to`.
pub fn renumbered<'a>(value: &Value<'a>, from: usize, to: usize) -> Value<'a> {
    let mut found = value.clone();
    for origin in &mut found.origins {
        if claim(&origin.path).is_some_and(|(id, _)| id == from) {
            let rest = &origin.path[CLAIMS.len()..];
            let tail = rest.find(['.', '[']).map_or("", |at| &rest[at..]);
            origin.path = format!("{CLAIMS}{to}{tail}");
        }
    }
    match &found.shape {
        Shape::Object(object) => {
            let fields = object.fields.iter().map(|(key, field)| {
                let value = renumbered(&field.value, from, to);
                (key.clone(), Field { value, ..field.clone() })
            });
            let rest = object.rest.as_ref().map(|rest| renumbered(rest, from, to));
            let fields = fields.collect();
            found.shape = Shape::Object(Rc::new(Object { fields, rest }));
        }
        Shape::List(element) => found.shape = Shape::List(Rc::new(renumbered(element, from, to))),
        _ => {}
    }
    found
}
