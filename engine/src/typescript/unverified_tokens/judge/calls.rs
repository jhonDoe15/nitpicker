use super::libraries::{FASTIFY, JOSE, Reads, Target, reads, verifies_requests};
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

/// A token that is read without a check, and how to check it.
struct Reading {
    tokens: Vec<String>,
    by_hand: bool,
    check: &'static str,
}

fn decode<'a>(judge: &mut Judge, site: &Call<'_, 'a>, reading: Reading) -> Value<'a> {
    if reading.tokens.is_empty() || judge.on_development_only() {
        return Value::server();
    }
    let checked = judge.verified.covers(&reading.tokens);
    judge.candidates.push(Candidate {
        place: (site.module, site.expression.span),
        call: (!reading.by_hand).then(|| written(site).to_string()),
        check: reading.check,
        tokens: reading.tokens,
        checked,
        superseded: false,
        header: false,
        trusts: Vec::new(),
    });
    claims(judge.candidates.len() - 1)
}

/// `decode` of a token that a call names.
fn called<'a>(judge: &mut Judge, site: &Call<'_, 'a>, (tokens, check): (Vec<String>, &'static str)) -> Value<'a> {
    let reading = Reading {
        tokens,
        by_hand: false,
        check,
    };
    decode(judge, site, reading)
}

fn verified<'a>(judge: &mut Judge, tokens: Vec<String>) -> Value<'a> {
    judge.verify(tokens);
    Value::caller(Origin::of(VERIFIED, "verified"))
}

/// The package a call goes to, what it is called on there, and the name called.
fn target<'s>(site: &'s Call) -> Option<Target<'s>> {
    let (source, owner, name) = match site.receiver {
        Some(receiver) => match &receiver.shape {
            Shape::Foreign { source, name } => (source, &**name, site.segments.last()?.as_str()),
            _ => return None,
        },
        None => match &site.function.shape {
            Shape::Foreign { source, name } => (source, "", &**name),
            _ => return None,
        },
    };
    Some(Target { source, owner, name })
}

fn first_tokens(site: &Call) -> Vec<String> {
    site.arguments.first().map_or_else(Vec::new, tokens_in)
}

fn library<'a>(judge: &mut Judge, site: &Call<'_, 'a>) -> Option<Value<'a>> {
    let target = target(site)?;
    let Target { source, name, .. } = target;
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
    let tokens = first_tokens(site);
    Some(match reads(&target, turns_off(site))? {
        Reads::Unchecked(check) => called(judge, site, (tokens, check)),
        Reads::Checked => verified(judge, tokens),
    })
}

/// A part of the request that a method reads by name.
fn keyed<'a>(base: &Origin, name: &str, key: &str) -> Option<Value<'a>> {
    let part = match name {
        "header" => base.member("headers").member(&key.to_lowercase()),
        "cookie" => base.member("cookies").member(key),
        "get" | "getAll" if base.path.ends_with(".headers") => base.member(&key.to_lowercase()),
        "get" | "getAll" => base.member(key),
        _ => return None,
    };
    Some(Value::caller(part))
}

/// What a method of the request, or of a part of it, answers.
fn of_request<'a>(judge: &mut Judge, site: &Call<'_, 'a>, name: &str) -> Option<Value<'a>> {
    let receiver = site.receiver?;
    if !matches!(receiver.shape, Shape::Caller) || !claims_in(receiver).is_empty() {
        return None;
    }
    let base = receiver.origins.first()?;
    let jwt = || vec!["req.jwt".to_string()];
    Some(match name {
        "jwtDecode" => called(judge, site, (jwt(), FASTIFY)),
        "jwtVerify" => verified(judge, jwt()),
        "getRequest" | "getClient" | "getContext" => request(),
        "json" | "formData" | "text" | "parseBody" => Value::caller(base.member("body")),
        _ => return keyed(base, name, literal(site.arguments.first())?),
    })
}

/// `JSON.parse` of a part of a token that was split by hand.
fn parsed<'a>(judge: &mut Judge, site: &Call<'_, 'a>) -> Option<Value<'a>> {
    let first = site.arguments.first()?;
    let found = first.reaching();
    if !found.iter().any(|origin| origin.path.contains(".jwtpart")) {
        return None;
    }
    let header = found.iter().all(|origin| origin.path.contains(".jwtpart.0"));
    let before = judge.candidates.len();
    let reading = Reading {
        tokens: tokens_in(first),
        by_hand: true,
        check: JOSE,
    };
    let decoded = decode(judge, site, reading);
    if let Some(candidate) = judge.candidates.get_mut(before) {
        candidate.header = header;
    }
    Some(decoded)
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
    (owner == Some("JSON") && name == "parse").then(|| parsed(judge, site))?
}

/// `decode` and `verify` of the `jwt` that Fastify adds to a server.
fn of_fastify<'a>(judge: &mut Judge, site: &Call<'_, 'a>, name: &str) -> Option<Value<'a>> {
    let on_jwt = site.segments.ends_with(&["jwt".to_string(), name.to_string()]);
    let fastify = matches!(target(site)?.source, "fastify" | "@fastify/jwt");
    if !(on_jwt && fastify) {
        return None;
    }
    let tokens = first_tokens(site);
    match name {
        "decode" => Some(called(judge, site, (tokens, FASTIFY))),
        "verify" => Some(verified(judge, tokens)),
        _ => None,
    }
}

/// The name that is called, as the code writes it.
fn called_name<'s>(site: &'s Call) -> &'s str {
    let member = match site.expression.callee.get_inner_expression() {
        Expression::StaticMemberExpression(member) => Some(member.property.name.as_str()),
        _ => None,
    };
    member
        .or_else(|| site.segments.last().map(String::as_str))
        .unwrap_or_default()
}

/// A decorator or guard that a factory of NestJS builds.
fn of_nest<'a>(site: &Call<'_, 'a>, name: &str) -> Option<Value<'a>> {
    match name {
        "createParamDecorator" => site.arguments.first().cloned(),
        "AuthGuard" => Some(Value::foreign(ALWAYS, name)),
        _ => None,
    }
}

pub fn call<'a>(judge: &mut Judge, site: &Call<'_, 'a>) -> Option<Value<'a>> {
    if matches!(&site.function.shape, Shape::Foreign { source, .. } if &**source == ALWAYS) {
        judge.verified.all = true;
        return None;
    }
    let name = called_name(site);
    let known = library(judge, site)
        .or_else(|| of_fastify(judge, site, name))
        .or_else(|| of_nest(site, name))
        .or_else(|| of_request(judge, site, name))
        .or_else(|| by_hand(judge, site, name));
    if known.is_none() {
        opaque::handed(judge, site, name);
    }
    known
}
