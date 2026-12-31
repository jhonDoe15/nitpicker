//! The members of a Kotlin type body. Kotlin ends a member at a line break, so a member ends where the next starts.
use super::{INTERFACE, Layout, Member, MemberInfo, Range};
use crate::java::tokens::Kind;

const MAX_MODIFIERS: usize = 16;
const CONTINUATIONS: [&str; 34] = [
    "=", ",", "(", "[", "->", ":", "&&", "||", "+", "-", "*", "/", "%", ".", "?.", "?:", "!", "==", "!=", "===", "!==",
    "<=", ">=", "..", "..<", "::", "in", "is", "as", "+=", "-=", "*=", "/=", "%=",
];

fn is_modifier(text: &str) -> bool {
    matches!(
        text,
        "public"
            | "private"
            | "protected"
            | "internal"
            | "open"
            | "final"
            | "abstract"
            | "sealed"
            | "data"
            | "enum"
            | "annotation"
            | "inner"
            | "value"
            | "inline"
            | "override"
            | "lateinit"
            | "const"
            | "suspend"
            | "operator"
            | "infix"
            | "tailrec"
            | "external"
            | "expect"
            | "actual"
            | "companion"
    )
}

fn is_keyword(text: &str) -> bool {
    matches!(
        text,
        "fun" | "val" | "var" | "class" | INTERFACE | "object" | "typealias" | "init" | "constructor"
    )
}

fn starts_line(layout: &Layout, index: usize) -> bool {
    let Some(previous) = index.checked_sub(1).and_then(|before| layout.tokens.get(before)) else {
        return true;
    };
    matches!(previous.text, ";" | "{")
        || (previous.line < layout.tokens[index].line && !CONTINUATIONS.contains(&previous.text))
}

/// Whether only modifiers stand between a token and a declaring keyword.
fn declares_ahead(layout: &Layout, index: usize) -> bool {
    (index..index + MAX_MODIFIERS)
        .map(|at| layout.text(at))
        .find(|text| is_keyword(text) || !is_modifier(text))
        .is_some_and(is_keyword)
}

fn starts_member(layout: &Layout, index: usize, from: usize) -> bool {
    (index == from || starts_line(layout, index)) && (layout.text(index) == "@" || declares_ahead(layout, index))
}

fn trimmed_end(layout: &Layout, start: usize, end: usize) -> usize {
    (start + 1..end)
        .rfind(|index| layout.text(*index) != ";")
        .map_or(start + 1, |last| last + 1)
}

/// The members of a body: each starts a line with an annotation, a modifier or a keyword.
pub fn members(layout: &Layout, range: Range) -> Vec<Member> {
    let mut starts = Vec::new();
    let mut declared = true;
    for index in layout.top_level(range) {
        let keyword = is_keyword(layout.text(index));
        if declared && starts_member(layout, index, range.from) {
            starts.push(index);
            declared = keyword;
        } else {
            declared = declared || keyword;
        }
    }
    let ends = starts.iter().skip(1).copied().chain([range.to]);
    starts
        .iter()
        .zip(ends)
        .map(|(start, end)| Member {
            start: *start,
            end: trimmed_end(layout, *start, end),
        })
        .collect()
}

fn function<'a>(layout: &Layout<'_, 'a>, range: Range) -> Option<MemberInfo<'a>> {
    let stops = layout.top_level(range);
    let mut stops = stops
        .into_iter()
        .filter(|index| matches!(layout.text(*index), "(" | "{" | "="));
    let paren = stops.find(|index| {
        let named = index
            .checked_sub(1)
            .and_then(|before| layout.tokens.get(before))
            .is_some_and(|token| token.kind == Kind::Identifier && token.text != "fun");
        layout.text(*index) != "(" || named
    })?;
    (layout.text(paren) == "(").then(|| MemberInfo {
        kind: Some("function"),
        name: layout.name_token(paren - 1),
        paren: Some(paren),
        ..MemberInfo::default()
    })
}

fn property<'a>(layout: &Layout<'_, 'a>, range: Range, kind: &'static str) -> Option<MemberInfo<'a>> {
    if layout.text(range.from) == "(" {
        return None;
    }
    let mark = layout.first_at(range, &[":", "=", "by", "get"]);
    let name = layout.last_name(range.from, mark.unwrap_or(range.to))?;
    Some(MemberInfo {
        kind: Some(kind),
        name: Some(name),
        ..MemberInfo::default()
    })
}

fn type_kind(modifiers: &[&str], keyword: &str) -> Option<&'static str> {
    if modifiers.contains(&"enum") {
        return Some("enum");
    }
    if modifiers.contains(&"annotation") {
        return Some("type");
    }
    match keyword {
        "class" | "object" => Some("class"),
        INTERFACE => Some(INTERFACE),
        "typealias" => Some("type"),
        _ => None,
    }
}

fn declared<'a>(layout: &Layout<'_, 'a>, index: usize, end: usize, modifiers: &[&str]) -> Option<MemberInfo<'a>> {
    let keyword = layout.text(index);
    let range = Range {
        from: index + 1,
        to: end,
    };
    if keyword == "fun" && layout.text(index + 1) == INTERFACE {
        return Some(MemberInfo {
            kind: Some(INTERFACE),
            name: layout.name_token(index + 2),
            is_type: true,
            ..MemberInfo::default()
        });
    }
    if let Some(kind) = type_kind(modifiers, keyword).filter(|_| type_kind(&[], keyword).is_some()) {
        let named = layout
            .tokens
            .get(index + 1)
            .filter(|token| token.kind == Kind::Identifier && !is_modifier(token.text));
        let companion = modifiers.contains(&"companion").then_some("Companion");
        return Some(MemberInfo {
            kind: Some(kind),
            name: named.map(|token| token.text).or(companion),
            is_type: true,
            keyword: Some(keyword),
            ..MemberInfo::default()
        });
    }
    match keyword {
        "fun" => function(layout, range),
        "val" => property(layout, range, "field"),
        "var" => property(layout, range, "variable"),
        _ => None,
    }
}

/// What the head of a member declares; nothing for an `init` block or a constructor.
pub fn member<'a>(layout: &Layout<'_, 'a>, member: Member) -> Option<MemberInfo<'a>> {
    let start = layout.annotations_end(member.start);
    let modifiers: Vec<&str> = (start..layout.tokens.len().min(start + MAX_MODIFIERS))
        .map(|index| layout.text(index))
        .take_while(|text| is_modifier(text))
        .collect();
    let info = declared(layout, start + modifiers.len(), member.end, &modifiers)?;
    Some(MemberInfo { modifiers, ..info })
}
