//! The reuse definitions and imports of one Java file, in the shape `readJvmDefinitions` in
//! `languages/java/adapters/reuse/source/jvm-definitions.mts` returns for Java: the top-level types, and the static
//! members and constants of each, read from the same token stream. Kotlin files stay on the TypeScript scanner.
mod lexer;
mod lookups;
#[cfg(test)]
mod tests;

use crate::java::members::{
    Found, ImportEntry, Layout, Member, MemberNames, Nested, Range, is_literal, read_header, top_level,
};
use crate::java::tokens;
use lexer::Token;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Definition {
    name: String,
    kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<usize>,
    lines: i64,
    exported: bool,
    export_names: Vec<String>,
    tokens: Vec<String>,
    text: String,
    used_locally: bool,
    start: usize,
    end: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    owner: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    supertypes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    qualifier: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    literal: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    overloads: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    entry: Option<bool>,
}

/// The fields of the TypeScript `Parsed` value, its two sets written as lists in insertion order.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Definitions {
    package_name: String,
    imports: Vec<ImportEntry>,
    tokens: Vec<Token>,
    header_end: usize,
    declared_types: Vec<String>,
    member_names: Vec<String>,
    definitions: Vec<Definition>,
}

fn export_name(found: &Found) -> String {
    found
        .owner
        .as_ref()
        .map_or_else(|| found.name.to_string(), |owner| format!("{owner}.{}", found.name))
}

fn overload_key(found: &Found) -> (Option<&'static str>, Option<String>, String) {
    (found.kind, found.owner.clone(), found.name.to_string())
}

struct Context<'a> {
    overloads: HashMap<(Option<&'static str>, Option<String>, String), usize>,
    main_types: HashSet<String>,
    positions: HashMap<&'a str, Vec<usize>>,
}

fn definition(layout: &Layout, found: &Found, context: &Context) -> Definition {
    let tokens = layout.tokens;
    let Member { start, end } = found.member;
    let texts: Vec<String> = tokens[start..end].iter().map(|token| token.text.to_string()).collect();
    let exported = !found.info.has("private");
    let base = export_name(found);
    let overloaded = context.overloads.get(&overload_key(found)).copied().unwrap_or(0) > 1;
    let qualified = if overloaded {
        format!("{base}({})", lookups::signature(layout, found.info.paren))
    } else {
        base.clone()
    };
    let used_locally = context
        .positions
        .get(found.name)
        .is_some_and(|indexes| indexes.iter().any(|index| *index < start || *index >= end));
    let line_of = |index: usize| tokens.get(index).map(|token| token.line as usize);
    let entry = if found.info.is_type {
        context.main_types.contains(found.name) || lookups::has_discovery_annotation(tokens, start, end)
    } else {
        found.name == "main"
    };
    let range = Range { from: start, to: end };
    Definition {
        name: found.name.to_string(),
        kind: found.kind.unwrap_or("").to_string(),
        line: line_of(start),
        lines: end.checked_sub(1).and_then(line_of).unwrap_or(0) as i64 - line_of(start).unwrap_or(0) as i64 + 1,
        exported,
        export_names: if exported { vec![base] } else { Vec::new() },
        text: texts.join(" "),
        tokens: texts,
        used_locally,
        start,
        end,
        owner: found.owner.clone(),
        supertypes: found.owner.as_ref().and(found.supertypes.clone()),
        qualifier: (qualified != found.name).then_some(qualified),
        literal: (found.kind == Some("const")).then(|| is_literal(layout.initializer(range))),
        overloads: (found.kind == Some("function")).then_some(true),
        entry: entry.then_some(true),
    }
}

/// The definitions and imports of Java source text.
pub fn read(source: &str) -> Definitions {
    let tokens = tokens::tokenize(source, false);
    let layout = Layout::new(&tokens, false);
    let header = read_header(&layout);
    let mut names = MemberNames::default();
    let found = top_level(&layout, &mut names, header.end, Nested::Skipped);
    let mut overloads = HashMap::new();
    for item in &found {
        *overloads.entry(overload_key(item)).or_insert(0) += 1;
    }
    let main_types = found
        .iter()
        .filter(|item| item.name == "main")
        .filter_map(|item| item.owner.clone())
        .collect();
    let context = Context {
        overloads,
        main_types,
        positions: lookups::name_positions(&tokens, header.end),
    };
    let definitions = found.iter().map(|item| definition(&layout, item, &context)).collect();
    Definitions {
        package_name: header.package_name,
        imports: header.imports,
        declared_types: lookups::declared_types(&tokens),
        member_names: names.order,
        header_end: header.end,
        definitions,
        tokens: tokens.iter().map(Token::from).collect(),
    }
}
