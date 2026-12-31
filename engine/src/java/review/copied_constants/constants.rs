//! The constants of production code that hold one literal.
use super::values::{Literal, initializer_value};
use crate::java::members::{Found, Layout, MemberNames, Nested, read_header, top_level};
use crate::java::tokens::tokenize;

pub struct Constant<'a> {
    pub name: &'a str,
    /// The type that declares it, nested types written `Outer.Inner`; none for a top-level Kotlin constant.
    pub owner: Option<String>,
    pub package: String,
    pub file: &'a str,
    pub value: Literal<'a>,
}

impl Constant<'_> {
    pub fn display_name(&self) -> String {
        match &self.owner {
            Some(owner) => format!("{owner}.{}", self.name),
            None => self.name.to_string(),
        }
    }
}

/// Whether a name is written as constants are: capitals and digits in words split by single underscores.
fn is_constant_name(name: &str) -> bool {
    name.len() >= 2
        && name.starts_with(|first: char| first.is_ascii_uppercase())
        && name.split('_').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit())
        })
}

fn value_of<'a>(layout: &Layout<'_, 'a>, found: &Found) -> Option<Literal<'a>> {
    if found.kind != Some("const") || found.info.has("private") || !is_constant_name(found.name) {
        return None;
    }
    let tokens = &layout.tokens[found.member.start..found.member.end];
    let assign = tokens.iter().position(|token| token.text == "=")?;
    let end = tokens.len() - usize::from(tokens.last().is_some_and(|token| token.text == ";"));
    let texts: Vec<&str> = tokens
        .get(assign + 1..end)?
        .iter()
        .take(3)
        .map(|token| token.text)
        .collect();
    initializer_value(&texts, layout.kotlin)
}

/// The constants of one file, those of nested types too.
pub fn constants_of<'a>(file: &'a str, text: &'a str, kotlin: bool) -> Vec<Constant<'a>> {
    let tokens = tokenize(text, kotlin);
    let layout = Layout::new(&tokens, kotlin);
    let header = read_header(&layout);
    top_level(&layout, &mut MemberNames::default(), header.end, Nested::Read)
        .into_iter()
        .filter_map(|found| {
            let value = value_of(&layout, &found)?;
            Some(Constant {
                name: found.name,
                owner: found.owner,
                package: header.package_name.clone(),
                file,
                value,
            })
        })
        .collect()
}
