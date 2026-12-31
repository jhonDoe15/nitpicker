//! The definitions and imports of a Java or Kotlin file, read from its tokens: the top-level types and members, and the
//! static members and constants of each type.
pub mod lookups;
#[cfg(test)]
mod tests;
pub mod written;

use crate::java::members::{
    Found, ImportEntry, Layout, Member, MemberNames, Nested, Range, is_literal, read_header, top_level,
};
use crate::java::tokens::{Token, tokenize};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Definition<'a> {
    pub name: &'a str,
    pub kind: &'static str,
    pub line: usize,
    pub lines: usize,
    pub exported: bool,
    pub export_names: Vec<String>,
    pub used_locally: bool,
    /// The tokens of the file it is made of.
    pub start: usize,
    pub end: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supertypes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qualifier: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub literal: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overloads: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<bool>,
}

pub struct Definitions<'a> {
    pub kotlin: bool,
    pub package_name: String,
    pub imports: Vec<ImportEntry>,
    pub tokens: Vec<Token<'a>>,
    /// The index of the first token after the package and the imports.
    pub header_end: usize,
    pub declared_types: Vec<&'a str>,
    pub member_names: Vec<String>,
    pub definitions: Vec<Definition<'a>>,
}

impl<'a> Definitions<'a> {
    pub fn texts(&self, definition: &Definition) -> impl Iterator<Item = &'a str> {
        self.tokens[definition.start..definition.end]
            .iter()
            .map(|token| token.text)
    }

    pub fn text(&self, definition: &Definition) -> String {
        self.texts(definition).collect::<Vec<_>>().join(" ")
    }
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

fn definition<'a>(layout: &Layout<'_, 'a>, found: Found<'a>, context: &Context) -> Definition<'a> {
    let tokens = layout.tokens;
    let Member { start, end } = found.member;
    let exported = !found.info.has("private");
    let base = export_name(&found);
    let overloaded = context.overloads.get(&overload_key(&found)).copied().unwrap_or(0) > 1;
    let qualified = if overloaded {
        format!("{base}({})", lookups::signature(layout, found.info.paren))
    } else {
        base.clone()
    };
    let used_locally = context
        .positions
        .get(found.name)
        .is_some_and(|indexes| indexes.iter().any(|index| *index < start || *index >= end));
    let entry = if found.info.is_type {
        context.main_types.contains(found.name) || lookups::has_discovery_annotation(tokens, start, end)
    } else {
        found.name == "main"
    };
    let (first, last) = (tokens[start].line as usize, tokens[end - 1].line as usize);
    let range = Range { from: start, to: end };
    Definition {
        name: found.name,
        kind: found.kind.unwrap_or(""),
        line: first,
        lines: last - first + 1,
        exported,
        export_names: if exported { vec![base] } else { Vec::new() },
        used_locally,
        start,
        end,
        qualifier: (qualified != found.name).then_some(qualified),
        literal: (found.kind == Some("const")).then(|| is_literal(layout.initializer(range))),
        overloads: (found.kind == Some("function")).then_some(true),
        entry: entry.then_some(true),
        supertypes: found.owner.as_ref().and(found.supertypes),
        owner: found.owner,
    }
}

/// The definitions and imports of Java or Kotlin source text.
pub fn read(source: &str, kotlin: bool) -> Definitions<'_> {
    let tokens = tokenize(source, kotlin);
    let layout = Layout::new(&tokens, kotlin);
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
        positions: lookups::name_positions(&layout, header.end),
    };
    let definitions = found
        .into_iter()
        .map(|item| definition(&layout, item, &context))
        .collect();
    Definitions {
        kotlin,
        package_name: header.package_name,
        imports: header.imports,
        declared_types: lookups::declared_types(&tokens),
        member_names: names.order,
        header_end: header.end,
        definitions,
        tokens,
    }
}
