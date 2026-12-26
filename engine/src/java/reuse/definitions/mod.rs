//! The reuse definitions and imports of one Java file, in the shape `readJvmDefinitions` in
//! `languages/java/adapters/reuse/source/jvm-definitions.mts` returns for Java: the top-level types, and the static
//! members and constants of each, read from the same token stream. Kotlin files stay on the TypeScript scanner.
mod layout;
mod lexer;
mod lookups;
#[cfg(test)]
mod tests;

use layout::{INTERFACE, ImportEntry, Layout, Member, MemberInfo, Range, is_literal, read_header};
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

/// A member kept as a definition: a top-level type, or a static member of one.
struct Found {
    info: MemberInfo,
    name: String,
    kind: Option<&'static str>,
    member: Member,
    owner: Option<String>,
    supertypes: Option<String>,
}

/// The names the members of the file declare, each once, in the order they are met.
#[derive(Default)]
struct MemberNames {
    order: Vec<String>,
    seen: HashSet<String>,
}

impl MemberNames {
    fn add(&mut self, name: &str) {
        if self.seen.insert(name.to_string()) {
            self.order.push(name.to_string());
        }
    }
}

fn const_kind(info: &MemberInfo, owner_kind: Option<&str>) -> Option<&'static str> {
    let kind = info.kind?;
    if matches!(kind, "variable" | "fields") || ["expect", "actual"].iter().any(|name| info.modifiers.contains(*name)) {
        return None;
    }
    if kind != "field" {
        return Some(kind);
    }
    let constant =
        owner_kind == Some(INTERFACE) || (info.modifiers.contains("static") && info.modifiers.contains("final"));
    constant.then_some("const")
}

fn supertypes_of(layout: &Layout, member: Member, body: Range) -> String {
    let header = Range {
        from: member.start,
        to: body.from.saturating_sub(1),
    };
    let mark = layout
        .top_level(header)
        .into_iter()
        .find(|index| matches!(layout.text(*index), "extends" | "implements" | ":"));
    match mark {
        Some(mark) if mark < header.to => layout.tokens[mark..header.to]
            .iter()
            .map(|token| token.text.as_str())
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::new(),
    }
}

/// The static members and constants of one type body.
fn static_members(
    layout: &Layout,
    names: &mut MemberNames,
    owner: (&str, Option<&'static str>),
    body: Range,
    supertypes: &str,
) -> Vec<Found> {
    let (owner, owner_kind) = owner;
    let mut found = Vec::new();
    for member in layout.members(body) {
        let info = layout.member(member);
        let Some(name) = info.name.clone() else { continue };
        names.add(&name);
        if info.is_type {
            continue;
        }
        let is_static =
            info.modifiers.contains("static") || (owner_kind == Some(INTERFACE) && info.kind == Some("field"));
        let kind = const_kind(&info, owner_kind);
        let constructor = info.kind == Some("function") && name == owner;
        if is_static && kind.is_some() && !constructor && !info.modifiers.contains("override") {
            let (owner, supertypes) = (Some(owner.to_string()), Some(supertypes.to_string()));
            found.push(Found {
                info,
                name,
                kind,
                member,
                owner,
                supertypes,
            });
        }
    }
    found
}

fn top_level(layout: &Layout, names: &mut MemberNames, header_end: usize) -> Vec<Found> {
    let mut found = Vec::new();
    for member in layout.members(Range {
        from: header_end,
        to: layout.tokens.len(),
    }) {
        let info = layout.member(member);
        let Some(name) = info.name.clone() else { continue };
        names.add(&name);
        if !info.is_type || const_kind(&info, None).is_none() {
            continue;
        }
        let members = match layout.body_of(member) {
            Some(body) if matches!(info.kind, Some("class" | "interface" | "enum")) => {
                let supertypes = supertypes_of(layout, member, body);
                static_members(layout, names, (name.as_str(), info.kind), body, &supertypes)
            }
            _ => Vec::new(),
        };
        let kind = info.kind;
        found.push(Found {
            info,
            name,
            kind,
            member,
            owner: None,
            supertypes: None,
        });
        found.extend(members);
    }
    found
}

fn export_name(found: &Found) -> String {
    found
        .owner
        .as_ref()
        .map_or_else(|| found.name.clone(), |owner| format!("{owner}.{}", found.name))
}

fn overload_key(found: &Found) -> (Option<&'static str>, Option<String>, String) {
    (found.kind, found.owner.clone(), found.name.clone())
}

struct Context<'a> {
    overloads: HashMap<(Option<&'static str>, Option<String>, String), usize>,
    main_types: HashSet<String>,
    positions: HashMap<&'a str, Vec<usize>>,
}

fn definition(layout: &Layout, found: &Found, context: &Context) -> Definition {
    let tokens = layout.tokens;
    let Member { start, end } = found.member;
    let texts: Vec<String> = tokens[start..end].iter().map(|token| token.text.clone()).collect();
    let exported = !found.info.modifiers.contains("private");
    let base = export_name(found);
    let overloaded = context.overloads.get(&overload_key(found)).copied().unwrap_or(0) > 1;
    let qualified = if overloaded {
        format!("{base}({})", lookups::signature(layout, found.info.paren))
    } else {
        base.clone()
    };
    let used_locally = context
        .positions
        .get(found.name.as_str())
        .is_some_and(|indexes| indexes.iter().any(|index| *index < start || *index >= end));
    let line_of = |index: usize| tokens.get(index).map(|token| token.line);
    let entry = if found.info.is_type {
        context.main_types.contains(&found.name) || lookups::has_discovery_annotation(tokens, start, end)
    } else {
        found.name == "main"
    };
    let range = Range { from: start, to: end };
    Definition {
        name: found.name.clone(),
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
    let tokens = lexer::tokenize(source);
    let layout = Layout::new(&tokens);
    let header = read_header(&layout);
    let mut names = MemberNames::default();
    let found = top_level(&layout, &mut names, header.end);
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
        tokens: tokens.clone(),
    }
}
