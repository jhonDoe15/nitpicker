use super::libraries::{FASTIFY, JOSE, Reads, reads, verifies_requests};
use super::{Candidate, Judge, VERIFIED, claims, claims_in, opaque, request, tokens_in};
use crate::typescript::value_flow::{Call, Origin, Shape, Value};
use oxc_ast::ast::{Argument, Expression};
use oxc_span::GetSpan;

pub const ALWAYS: &str = "nitpicker:verifies";

fn literal<'v>(value: Option<&'v Value>) -> Option<&'v str> {
    match value.map(|value| &value.shape) {
        Some(Shape::Literal(text)) => Some(text),
        _ => None,
    }
}

pub fn written<'a>(site: &Call<'_, 'a>) -> &'a str {
    let span = site.expression.callee.span();
    &site.text[span.start as usize..span.end as usize]
}

fn turns_off(site: &Call) -> bool {
    matches!(site.expression.arguments.get(2), Some(Argument::BooleanLiteral(found)) if found.value)
}

fn decode<'a>(
    judge: &mut Judge,
    site: &Call<'_, 'a>,
    tokens: Vec<String>,
    by_hand: bool,
    check: &'static str,
) -> Value<'a> {
    if tokens.is_empty() || judge.on_development_only() {
        return Value::server();
    }
    let checked = judge.verified.covers(&tokens);
    judge.candidates.push(Candidate {
        place: (site.module, site.expression.span),
        call: (!by_hand).then(|| written(site).to_string()),
        check,
        tokens,
        checked,
        superseded: false,
        header: false,
        trusts: Vec::new(),
    });
    claims(judge.candidates.len() - 1)
}

fn verified<'a>(judge: &mut Judge, tokens: Vec<String>) -> Value<'a> {
    judge.verify(tokens);
    Value::caller(Origin::of(VERIFIED, "verified"))
}

/// The package a call goes to, what it is called on there, and the name called.
fn target<'s>(site: &'s Call) -> Option<(&'s str, &'s str, &'s str)> {
    match site.receiver {
        Some(receiver) => match &receiver.shape {
            Shape::Foreign { source, name } => Some((source, name, site.segments.last()?)),
            _ => None,
        },
        None => match &site.function.shape {
            Shape::Foreign { source, name } => Some((source, "", name)),
            _ => None,
        },
    }
}

fn library<'a>(judge: &mut Judge, site: &Call<'_, 'a>) -> Option<Value<'a>> {
    let (source, owner, name) = target(site)?;
    if verifies_requests(source, name) {
        return Some(Value::foreign(ALWAYS, name));
    }
    if source == "fast-jwt" && matches!(name, "createDecoder" | "createVerifier") {
        let made = if name == "createDecoder" { "decoder" } else { "verifier" };
        return Some(Value::foreign(source, made));
    }
    if source == "next/headers" && matches!(name, "cookies" | "headers") {
        return Some(Value::caller(Origin::of(&format!("req.{name}"), name)));
    }
    let tokens = site.arguments.first().map(tokens_in).unwrap_or_default();
    Some(match reads(source, owner, name, turns_off(site))? {
        Reads::Unchecked(check) => decode(judge, site, tokens, false, check),
        Reads::Checked => verified(judge, tokens),
    })
}

/// What a method of the request, or of a part of it, answers.
fn of_request<'a>(judge: &mut Judge, site: &Call<'_, 'a>, name: &str) -> Option<Value<'a>> {
    let receiver = site.receiver?;
    if !matches!(receiver.shape, Shape::Caller) || !claims_in(receiver).is_empty() {
        return None;
    }
    let base = receiver.origins.first()?;
    let part = |origin: Origin| Value::caller(origin);
    let key = literal(site.arguments.first());
    let keyed = |root: &str, key: &str| {
        let lowered = if root == "headers" {
            key.to_lowercase()
        } else {
            key.to_string()
        };
        part(base.member(root).member(&lowered))
    };
    Some(match (name, key) {
        ("jwtDecode", _) => decode(judge, site, vec!["req.jwt".to_string()], false, FASTIFY),
        ("jwtVerify", _) => verified(judge, vec!["req.jwt".to_string()]),
        ("getRequest" | "getClient" | "getContext", _) => request(),
        ("json" | "formData" | "text" | "parseBody", _) => part(base.member("body")),
        ("header", Some(key)) => keyed("headers", key),
        ("cookie", Some(key)) => keyed("cookies", key),
        ("get" | "getAll", Some(key)) => {
            let lowered = if base.path.ends_with(".headers") {
                key.to_lowercase()
            } else {
                key.to_string()
            };
            part(base.member(&lowered))
        }
        _ => return None,
    })
}

fn by_hand<'a>(judge: &mut Judge, site: &Call<'_, 'a>, name: &str) -> Option<Value<'a>> {
    let first = site.arguments.first();
    if name == "split" && literal(first) == Some(".") {
        let receiver = site.receiver?;
        let base = receiver.reaching().into_iter().next()?;
        return (!tokens_in(receiver).is_empty()).then(|| Value::caller(base.member("jwtpart")));
    }
    let owner = site.segments.first().map(String::as_str);
    if name == "atob" || (owner == Some("Buffer") && name == "from") {
        return first.cloned();
    }
    if owner != Some("JSON") || name != "parse" {
        return None;
    }
    let found = first?.reaching();
    if !found.iter().any(|origin| origin.path.contains(".jwtpart")) {
        return None;
    }
    let header = found.iter().all(|origin| origin.path.contains(".jwtpart.0"));
    let before = judge.candidates.len();
    let decoded = decode(judge, site, tokens_in(first?), true, JOSE);
    if let Some(candidate) = judge.candidates.get_mut(before) {
        candidate.header = header;
    }
    Some(decoded)
}

pub fn call<'a>(judge: &mut Judge, site: &Call<'_, 'a>) -> Option<Value<'a>> {
    let member = match site.expression.callee.get_inner_expression() {
        Expression::StaticMemberExpression(member) => Some(member.property.name.as_str()),
        _ => None,
    };
    let name = member
        .or_else(|| site.segments.last().map(String::as_str))
        .unwrap_or_default();
    let of_fastify = site.segments.ends_with(&["jwt".to_string(), name.to_string()]);
    if matches!(&site.function.shape, Shape::Foreign { source, .. } if &**source == ALWAYS) {
        judge.verified.all = true;
        return None;
    }
    if let Some(found) = library(judge, site) {
        return Some(found);
    }
    if of_fastify && matches!(target(site), Some(("fastify" | "@fastify/jwt", ..))) {
        let tokens = site.arguments.first().map(tokens_in).unwrap_or_default();
        match name {
            "decode" => return Some(decode(judge, site, tokens, false, FASTIFY)),
            "verify" => return Some(verified(judge, tokens)),
            _ => {}
        }
    }
    if name == "createParamDecorator" {
        return site.arguments.first().cloned();
    }
    if name == "AuthGuard" {
        return Some(Value::foreign(ALWAYS, name));
    }
    if let Some(found) = of_request(judge, site, name).or_else(|| by_hand(judge, site, name)) {
        return Some(found);
    }
    opaque::handed(judge, site, name);
    None
}
