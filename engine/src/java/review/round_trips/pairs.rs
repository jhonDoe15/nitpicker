//! The inverse pairs among the public functions of each type and of a Kotlin file.
use crate::java::members::{INTERFACE, Layout, Member, MemberInfo, Range, read_header};
use crate::java::review::Main;
use crate::round_trip_names::{self, round_trip_pairs};
use regex::Regex;
use std::sync::LazyLock;

/// A name that can be one half of a pair.
static PAIR_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?-u:\b)(?:[tT]o[A-Z_]|[fF]rom[A-Z_]|(?:[dD]umps?|[lL]oads?|[eE]ncode|[dD]ecode|[sS]eriali[sz]e",
        r"|[dD]eseriali[sz]e|[mM]arshal|[uU]nmarshal|[pP]arse|[fF]ormat|[pP]ack|[uU]npack|[eE]ncrypt|[dD]ecrypt",
        r"|[cC]ompress|[dD]ecompress|[eE]scape|[uU]nescape)(?:[^a-z0-9]|$))",
    ))
    .expect("pattern")
});

#[derive(Clone)]
pub struct Side {
    pub is_static: bool,
}

pub type Function = round_trip_names::Member<Side>;

/// A pair and the type that declares it, a nested one as `Outer.Inner`.
pub struct Shown {
    pub owner: Option<String>,
    pub earlier: Function,
    pub later: Function,
    pub inner: Function,
    pub outer: Function,
}

struct Entry<'a> {
    member: Member,
    info: MemberInfo<'a>,
    name: &'a str,
}

struct Type<'a> {
    entry: Entry<'a>,
    owner: String,
}

/// What kind of type functions are read from.
#[derive(Clone, Copy)]
struct Holder<'a> {
    kind: Option<&'a str>,
    /// Whether Kotlin calls them without an object.
    statics: bool,
}

fn entries<'a>(layout: &Layout<'_, 'a>, range: Range) -> Vec<Entry<'a>> {
    let members = layout.members(range).into_iter();
    members
        .filter_map(|member| {
            let info = layout.member(member)?;
            let name = info.name?;
            Some(Entry { member, info, name })
        })
        .collect()
}

fn is_visible(layout: &Layout, info: &MemberInfo, holder: Holder) -> bool {
    if layout.kotlin {
        !(info.has("private") || info.has("protected"))
    } else {
        info.has("public") || holder.kind == Some(INTERFACE)
    }
}

fn is_implemented(layout: &Layout, Entry { member, info, .. }: &Entry) -> bool {
    if info.has("abstract") {
        return false;
    }
    let after = info.paren.unwrap_or(member.start)..member.end;
    layout.body_of(*member).is_some() || (layout.kotlin && after.into_iter().any(|at| layout.text(at) == "="))
}

fn functions_in(layout: &Layout, entries: &[Entry], holder: Holder) -> Vec<Function> {
    entries
        .iter()
        .filter(|entry| entry.info.kind == Some("function") && !entry.info.is_type)
        .filter(|entry| is_visible(layout, &entry.info, holder) && is_implemented(layout, entry))
        .map(|entry| {
            let name_at = entry.info.paren.map_or(entry.member.start, |paren| paren - 1);
            Function {
                name: entry.name.to_string(),
                line: layout.tokens.get(name_at).map_or(0, |token| token.line),
                value: Side {
                    is_static: if layout.kotlin {
                        holder.statics
                    } else {
                        entry.info.has("static")
                    },
                },
            }
        })
        .collect()
}

fn companion_functions(layout: &Layout, own: &[Entry]) -> Vec<Function> {
    let holder = Holder {
        kind: None,
        statics: true,
    };
    own.iter()
        .filter(|entry| entry.info.keyword == Some("object") && entry.info.has("companion"))
        .filter_map(|entry| layout.body_of(entry.member))
        .flat_map(|body| functions_in(layout, &entries(layout, body), holder))
        .collect()
}

/// Whether a type is an adapter whose `marshal` and `unmarshal` a framework calls.
fn is_adapter(layout: &Layout, header: Range) -> bool {
    let (mut depth, mut supertypes) = (0, false);
    (header.from..header.to).any(|at| {
        let text = layout.text(at);
        for character in text.chars() {
            depth += match character {
                '<' | '(' => 1,
                '>' | ')' => -1,
                _ => 0,
            };
        }
        if depth != 0 {
            return false;
        }
        supertypes |= matches!(text, "extends" | "implements" | ":");
        supertypes && matches!(text, "XmlAdapter" | "Converter")
    })
}

fn functions_of(layout: &Layout, declared: &Entry, body: Range, own: &[Entry]) -> Vec<Function> {
    let kind = declared.info.keyword.or(declared.info.kind);
    let holder = Holder {
        kind,
        statics: kind == Some("object"),
    };
    let header = Range {
        from: declared.member.start,
        to: body.from,
    };
    let adapter = is_adapter(layout, header);
    let mut functions = functions_in(layout, own, holder);
    functions.retain(|function| !(adapter && matches!(function.name.as_str(), "marshal" | "unmarshal")));
    if layout.kotlin {
        functions.extend(companion_functions(layout, own));
    }
    functions
}

fn shown(functions: &[Function], owner: Option<&str>) -> Vec<Shown> {
    let pairs = round_trip_pairs(functions).into_iter();
    pairs
        .map(|pair| Shown {
            owner: owner.map(str::to_string),
            earlier: pair.earlier.clone(),
            later: pair.later.clone(),
            inner: pair.inner.clone(),
            outer: pair.outer.clone(),
        })
        .collect()
}

pub fn pairs_in(main: &Main) -> Vec<Shown> {
    if !PAIR_WORD.is_match(main.text) {
        return Vec::new();
    }
    let layout = Layout::new(&main.source.tokens, main.source.kotlin);
    let top = entries(
        &layout,
        Range {
            from: read_header(&layout).end,
            to: layout.tokens.len(),
        },
    );
    let mut found = Vec::new();
    if layout.kotlin {
        let holder = Holder {
            kind: None,
            statics: true,
        };
        found.extend(shown(&functions_in(&layout, &top, holder), None));
    }
    let types = top.into_iter().filter(|entry| entry.info.is_type);
    let mut pending: Vec<Type> = types
        .map(|entry| Type {
            owner: entry.name.to_string(),
            entry,
        })
        .collect();
    let mut next = 0;
    while next < pending.len() {
        let Type { entry, owner } = &pending[next];
        next += 1;
        let Some(body) = layout.body_of(entry.member).filter(|_| !entry.info.has("private")) else {
            continue;
        };
        let own = entries(&layout, body);
        found.extend(shown(&functions_of(&layout, entry, body, &own), Some(owner)));
        let owner = owner.clone();
        let inner = own
            .into_iter()
            .filter(|entry| entry.info.is_type && !entry.info.has("companion"));
        pending.extend(inner.map(|entry| Type {
            owner: format!("{owner}.{}", entry.name),
            entry,
        }));
    }
    found
}
