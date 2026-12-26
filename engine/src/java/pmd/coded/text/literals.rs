//! Rules about repeated and hard coded string literals.
use crate::java::helpers::grouped;
use crate::java::pmd::coded::ctx::{Ctx, Hit};
use crate::java::pmd::coded::logging::log_message;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

/// PMD's `StringUtil.escapeJava` inside double quotes.
pub fn printable(value: &str) -> String {
    let mut out = String::from("\"");
    for unit in value.encode_utf16() {
        match unit {
            0 => {}
            8 => out.push_str("\\b"),
            9 => out.push_str("\\t"),
            10 => out.push_str("\\n"),
            12 => out.push_str("\\f"),
            13 => out.push_str("\\r"),
            34 => out.push_str("\\\""),
            39 => out.push_str("\\'"),
            92 => out.push_str("\\\\"),
            unit if !(0x20..=0x7e).contains(&unit) => {
                let _ = write!(out, "\\u{unit:04x}");
            }
            unit => out.push(char::from(unit as u8)),
        }
    }
    out.push('"');
    out
}

fn declarative_literals(ctx: &Ctx) -> HashSet<u32> {
    let mut literals = HashSet::new();
    if ctx.property_flag("skipAnnotations", true) {
        for &annotation in ctx.all("Annotation") {
            literals.extend(ctx.below(annotation).filter(|&node| ctx.is(node, "StringLiteral")));
        }
    }
    for &constant in ctx.all("EnumConstant") {
        literals.extend(
            ctx.arguments(constant)
                .into_iter()
                .filter(|&node| ctx.is(node, "StringLiteral")),
        );
    }
    literals
}

fn exclude_log_messages(ctx: &Ctx, literals: &mut HashSet<u32>) {
    let mut pending = Vec::<u32>::new();
    for &call in ctx.all("MethodCall") {
        let Some(message) = log_message(ctx, call) else {
            continue;
        };
        pending.push(message);
        while let Some(part) = pending.pop() {
            match ctx.name(part) {
                "StringLiteral" => {
                    literals.insert(part);
                }
                "InfixExpression" if ctx.text(part, "Operator") == "+" => pending.extend_from_slice(ctx.kids(part)),
                _ => {}
            }
        }
    }
}

pub fn avoid_duplicate_literals(ctx: &Ctx, out: &mut Vec<Hit>) {
    let threshold = ctx
        .property("maxDuplicateLiterals")
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(4);
    let minimum = 2 + ctx
        .property("minimumLength")
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(3);
    let mut excluded = declarative_literals(ctx);
    exclude_log_messages(ctx, &mut excluded);
    let exceptions = ctx.property_list("exceptionList", &[]);
    let mut seen: HashMap<String, Vec<u32>> = HashMap::new();
    for &literal in ctx.all("StringLiteral") {
        let image = ctx.text(literal, "Image");
        let length = image.encode_utf16().count();
        if length < minimum || excluded.contains(&literal) {
            continue;
        }
        let inner: String = image
            .chars()
            .skip(1)
            .take(image.chars().count().saturating_sub(2))
            .collect();
        if exceptions.contains(&inner) {
            continue;
        }
        seen.entry(image).or_default().push(literal);
    }
    let mut found: Vec<&Vec<u32>> = seen.values().filter(|all| all.len() >= threshold).collect();
    found.sort_unstable();
    for all in found {
        let first = all[0];
        let line = ctx.whole(first, "BeginLine").unwrap_or(0) as usize;
        let args = vec![
            printable(&ctx.text(first, "ConstValue")),
            grouped(all.len()),
            grouped(line),
        ];
        out.push(Hit {
            node: first,
            args,
            message: None,
        });
    }
}
