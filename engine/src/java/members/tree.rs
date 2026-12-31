//! The definitions of a file: its top-level types and members, and the static members and constants of its types.
use super::{INTERFACE, Layout, Member, MemberInfo, Range};
use std::collections::HashSet;

const OBJECT: &str = "object";

/// Whether to go into the types that a type declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nested {
    Skipped,
    Read,
}

/// A member kept as a definition: a top-level type or member, or a static member of a type.
pub struct Found<'a> {
    pub info: MemberInfo<'a>,
    pub name: &'a str,
    pub kind: Option<&'static str>,
    pub member: Member,
    /// The type that holds a static member; a nested one is written `Outer.Inner`.
    pub owner: Option<String>,
    pub supertypes: Option<String>,
}

/// The names the members of the file declare, each once, in the order they are met.
#[derive(Default)]
pub struct MemberNames {
    pub order: Vec<String>,
    seen: HashSet<String>,
}

impl MemberNames {
    fn add(&mut self, name: &str) {
        if self.seen.insert(name.to_string()) {
            self.order.push(name.to_string());
        }
    }
}

struct Type<'a> {
    info: MemberInfo<'a>,
    member: Member,
    name: String,
}

struct Owner<'o> {
    name: &'o str,
    kind: Option<&'o str>,
    body: Range,
    supertypes: &'o str,
}

struct Search<'s, 't, 'a> {
    layout: &'s Layout<'t, 'a>,
    names: &'s mut MemberNames,
    nested: Nested,
}

fn definition_kind(layout: &Layout, info: &MemberInfo, owner_kind: Option<&str>) -> Option<&'static str> {
    let kind = info.kind?;
    if matches!(kind, "variable" | "fields") || info.has("expect") || info.has("actual") {
        return None;
    }
    if kind != "field" {
        return Some(kind);
    }
    let constant = layout.kotlin || owner_kind == Some(INTERFACE) || (info.has("static") && info.has("final"));
    constant.then_some("const")
}

fn supertypes_of(layout: &Layout, member: Member, body: Range) -> String {
    let header = Range {
        from: member.start,
        to: body.from.saturating_sub(1),
    };
    match layout.first_at(header, &["extends", "implements", ":"]) {
        Some(mark) => layout.tokens[mark..header.to]
            .iter()
            .map(|token| token.text)
            .collect::<Vec<_>>()
            .join(" "),
        None => String::new(),
    }
}

impl<'a> Search<'_, '_, 'a> {
    /// The static members and constants of one type body.
    fn static_members(&mut self, owner: &Owner, found: &mut Vec<Found<'a>>) {
        let layout = self.layout;
        for member in layout.members(owner.body) {
            let Some(info) = layout.member(member) else { continue };
            let Some(name) = info.name else { continue };
            self.names.add(name);
            if info.is_type {
                continue;
            }
            let is_static =
                layout.kotlin || info.has("static") || (owner.kind == Some(INTERFACE) && info.kind == Some("field"));
            let kind = definition_kind(layout, &info, owner.kind);
            let constructor = info.kind == Some("function") && name == owner.name;
            if is_static && kind.is_some() && !constructor && !info.has("override") {
                found.push(Found {
                    info,
                    name,
                    kind,
                    member,
                    owner: Some(owner.name.to_string()),
                    supertypes: Some(owner.supertypes.to_string()),
                });
            }
        }
    }

    fn companions(&mut self, name: &str, body: Range, supertypes: &str, found: &mut Vec<Found<'a>>) {
        let layout = self.layout;
        for member in layout.members(body) {
            let companion = layout
                .member(member)
                .is_some_and(|info| info.keyword == Some(OBJECT) && info.has("companion"));
            let Some(inner) = layout.body_of(member).filter(|_| companion) else {
                continue;
            };
            let own = supertypes_of(layout, member, inner);
            let owner = Owner {
                name,
                kind: Some(OBJECT),
                body: inner,
                supertypes: &format!("{supertypes}|{own}"),
            };
            self.static_members(&owner, found);
        }
    }

    fn type_members(&mut self, entry: &Type<'a>, body: Range, found: &mut Vec<Found<'a>>) {
        let supertypes = supertypes_of(self.layout, entry.member, body);
        let kotlin = self.layout.kotlin;
        let kind = if kotlin { entry.info.keyword } else { entry.info.kind };
        let holds_static = if kotlin {
            kind == Some(OBJECT)
        } else {
            matches!(kind, Some("class" | "enum" | INTERFACE))
        };
        if holds_static {
            let owner = Owner {
                name: &entry.name,
                kind,
                body,
                supertypes: &supertypes,
            };
            self.static_members(&owner, found);
        }
        if kotlin && matches!(kind, Some("class" | INTERFACE)) {
            self.companions(&entry.name, body, &supertypes, found);
        }
    }

    fn nested_types(&self, name: &str, body: Range) -> Vec<Type<'a>> {
        let layout = self.layout;
        let declared = layout.members(body).into_iter().filter_map(|member| {
            let info = layout.member(member)?;
            let inner = info.name?;
            (info.is_type && !info.has("private") && !info.has("companion")).then(|| Type {
                info,
                member,
                name: format!("{name}.{inner}"),
            })
        });
        declared.collect()
    }

    /// The members of a type and, where wanted, of the types in it, level by level.
    fn type_tree(&mut self, info: MemberInfo<'a>, name: &str, member: Member, found: &mut Vec<Found<'a>>) {
        let mut pending = vec![Type {
            info,
            member,
            name: name.to_string(),
        }];
        let mut next = 0;
        while next < pending.len() {
            if let Some(body) = self.layout.body_of(pending[next].member) {
                self.type_members(&pending[next], body, found);
                if self.nested == Nested::Read {
                    pending.extend(self.nested_types(&pending[next].name, body));
                }
            }
            next += 1;
        }
    }
}

/// The definitions of a file after its header, each type before its members.
pub fn top_level<'a>(layout: &Layout<'_, 'a>, names: &mut MemberNames, from: usize, nested: Nested) -> Vec<Found<'a>> {
    let mut search = Search { layout, names, nested };
    let mut found = Vec::new();
    for member in layout.members(Range {
        from,
        to: layout.tokens.len(),
    }) {
        let Some(info) = layout.member(member) else { continue };
        let Some(name) = info.name else { continue };
        search.names.add(name);
        let kind = definition_kind(layout, &info, None);
        if kind.is_none() || !(info.is_type || layout.kotlin) {
            continue;
        }
        found.push(Found {
            info: info.clone(),
            name,
            kind,
            member,
            owner: None,
            supertypes: None,
        });
        if info.is_type {
            search.type_tree(info, name, member, &mut found);
        }
    }
    found
}
