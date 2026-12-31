//! Calls into code that cannot be read, and into the project: what they do with a token or a claim.
use super::calls::written;
use super::{Judge, Kind, claims_in, renumbered, tokens_in};
use crate::typescript::value_flow::{Call, Shape, Value};

/// Calls that are given a token without judging it.
const INERT: [&str; 29] = [
    "trace",
    "isArray",
    "isString",
    "isEmpty",
    "isJWT",
    "encodeURIComponent",
    "setHeader",
    "log",
    "info",
    "warn",
    "error",
    "debug",
    "setUser",
    "captureException",
    "String",
    "Boolean",
    "parse",
    "stringify",
    "from",
    "atob",
    "decodeURIComponent",
    "cookie",
    "set",
    "send",
    "json",
    "create",
    "update",
    "upsert",
    "insert",
];
const WRITES: [&str; 12] = [
    "create",
    "createMany",
    "update",
    "updateMany",
    "upsert",
    "insert",
    "insertOne",
    "insertMany",
    "save",
    "delete",
    "deleteMany",
    "updateOne",
];
const LOOKUPS: [&str; 20] = [
    "find",
    "findOne",
    "findMany",
    "findFirst",
    "findUnique",
    "findUniqueOrThrow",
    "findFirstOrThrow",
    "findById",
    "findOneBy",
    "findBy",
    "findAll",
    "findAndCount",
    "count",
    "aggregate",
    "groupBy",
    "query",
    "execute",
    "bind",
    "eq",
    "where",
];
const CHANGES: [&str; 8] = [
    "findByIdAndUpdate",
    "findByIdAndDelete",
    "findOneAndUpdate",
    "findOneAndDelete",
    "deleteOne",
    "destroy",
    "remove",
    "softDelete",
];
const SIGNING: [&str; 7] = [
    "sign",
    "signAsync",
    "seal",
    "encrypt",
    "createSession",
    "setSession",
    "signToken",
];
fn is_project(value: &Value) -> bool {
    matches!(
        value.shape,
        Shape::Function(..) | Shape::Object(_) | Shape::Instance(..) | Shape::Class(..) | Shape::Module(_)
    )
}

/// What a call into code that cannot be read does with a token or a claim it is given.
pub fn handed(judge: &mut Judge, site: &Call, name: &str) {
    if site.receiver.is_some_and(is_project) || is_project(site.function) {
        return;
    }
    let on_data = site
        .receiver
        .is_some_and(|receiver| matches!(receiver.shape, Shape::Caller));
    let records = LOOKUPS.contains(&name) || CHANGES.contains(&name) || WRITES.contains(&name);
    for argument in site.arguments {
        if SIGNING.contains(&name) {
            judge.trusted(argument, Kind::Token);
        } else if name == "set" && site.receiver.is_some_and(|receiver| !receiver.reaching().is_empty()) {
            let cookies = written(site).contains("cookies");
            judge.trusted(argument, if cookies { Kind::Token } else { Kind::User });
        } else if records && !on_data {
            judge.trusted(argument, Kind::Records);
        }
    }
    let judges = !on_data && !INERT.contains(&name) && !WRITES.contains(&name);
    if judges {
        let given: Vec<String> = site.arguments.iter().flat_map(tokens_in).collect();
        for (id, _) in site.arguments.iter().flat_map(claims_in) {
            judge.sent_along(id, &given);
        }
        judge.verify(given);
    }
}

/// A function that only hands back what it decoded of its argument is reported where it is called.
pub fn returned<'a>(judge: &mut Judge, site: &Call<'_, 'a>, found: Value<'a>) -> Value<'a> {
    let given: Vec<String> = site.arguments.iter().flat_map(tokens_in).collect();
    if given.is_empty() {
        return found;
    }
    let mut result = found;
    for (id, _) in claims_in(&result) {
        let Some(known) = judge.candidates.get(id) else {
            continue;
        };
        let span = site.expression.span;
        let inside = known.place.0 == site.module && span.start <= known.place.1.start && known.place.1.end <= span.end;
        if known.superseded || inside || !known.tokens.iter().any(|token| given.contains(token)) {
            continue;
        }
        let mut moved = known.clone();
        moved.place = (site.module, span);
        moved.call = Some(written(site).to_string());
        moved.trusts.retain(|trust| trust.kind != Kind::Readable);
        judge.candidates[id].superseded = true;
        judge.candidates.push(moved);
        result = renumbered(&result, id, judge.candidates.len() - 1);
    }
    result
}
