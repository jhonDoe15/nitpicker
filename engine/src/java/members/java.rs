//! The members of a Java type body.
use super::{INTERFACE, Layout, Member, MemberInfo, Range, angle_step};

const JAVA_MODIFIERS: [&str; 15] = [
    "public",
    "protected",
    "private",
    "static",
    "final",
    "abstract",
    "native",
    "synchronized",
    "transient",
    "volatile",
    "strictfp",
    "default",
    "sealed",
    "non",
    "-",
];
const JAVA_MEMBER_MARKS: [&str; 4] = ["(", "=", ";", "{"];

fn java_type(text: &str) -> Option<&'static str> {
    match text {
        "class" | "record" => Some("class"),
        "enum" => Some("enum"),
        INTERFACE => Some(INTERFACE),
        _ => None,
    }
}

/// The members of a class body, or of the file after its header: each ends at a `;` or a closing brace that
/// is not part of an initializer.
pub fn members(layout: &Layout, range: Range) -> Vec<Member> {
    let mut members = Vec::new();
    let mut start = range.from;
    for index in layout.top_level(range) {
        let end = member_end(layout, start, index);
        if let Some(end) = end
            && end - start > 1
        {
            members.push(Member { start, end });
        }
        start = end.unwrap_or(start);
    }
    members
}

fn member_end(layout: &Layout, start: usize, index: usize) -> Option<usize> {
    match layout.text(index) {
        "{" if !is_initializer_brace(layout, start, index) => Some(layout.skip_nested(index) + 1),
        ";" => Some(index + 1),
        _ => None,
    }
}

fn is_initializer_brace(layout: &Layout, start: usize, index: usize) -> bool {
    layout
        .top_level(Range { from: start, to: index })
        .into_iter()
        .any(|at| matches!(layout.text(at), "=" | "->"))
}

fn modifiers<'a>(layout: &Layout<'_, 'a>, from: usize) -> (Vec<&'a str>, usize) {
    let mut modifiers = Vec::new();
    let mut index = from;
    loop {
        let text = layout.text(index);
        if text == "@" && layout.text(index + 1) != INTERFACE {
            index = layout.annotations_end(index);
        } else if JAVA_MODIFIERS.contains(&text) {
            modifiers.push(text);
            index += 1;
        } else {
            return (modifiers, index);
        }
    }
}

fn declares_several(layout: &Layout, range: Range) -> bool {
    let (mut depth, mut assigned) = (0_i64, false);
    for index in layout.top_level(range) {
        let text = layout.text(index);
        if !assigned {
            depth += angle_step(text);
        }
        assigned = assigned || text == "=";
        if text == "," && depth == 0 {
            return true;
        }
    }
    false
}

/// What the head of a member declares.
pub fn member<'a>(layout: &Layout<'_, 'a>, member: Member) -> MemberInfo<'a> {
    let (modifiers, index) = modifiers(layout, member.start);
    let info = |kind: &'static str, name: Option<&'a str>| MemberInfo {
        modifiers,
        kind: Some(kind),
        name,
        ..MemberInfo::default()
    };
    let text = layout.text(index);
    if text == "@" && layout.text(index + 1) == INTERFACE {
        return MemberInfo {
            is_type: true,
            ..info("type", layout.name_token(index + 2))
        };
    }
    if let Some(kind) = java_type(text) {
        return MemberInfo {
            is_type: true,
            ..info(kind, layout.name_token(index + 1))
        };
    }
    let range = Range {
        from: index,
        to: member.end,
    };
    let mark = layout.first_at(range, &JAVA_MEMBER_MARKS);
    if let Some(paren) = mark.filter(|mark| layout.text(*mark) == "(") {
        let name = paren.checked_sub(1).and_then(|before| layout.name_token(before));
        return MemberInfo {
            paren: Some(paren),
            ..info("function", name)
        };
    }
    let several = declares_several(layout, range);
    info(
        if several { "fields" } else { "field" },
        layout.last_name(index, mark.unwrap_or(member.end)),
    )
}
