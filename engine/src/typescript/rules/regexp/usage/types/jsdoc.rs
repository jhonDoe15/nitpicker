//! `getJSDoc` of the plugin's type tracker: the `/** ... */` block written right before a node, its tags read the
//! way comment-parser reads them. Only a type that is one name is read; any other type the tracker would parse
//! with jsdoc-type-pratt-parser leaves the file to ESLint.
use super::calls::unknown_array;
use super::data::{Return, Ty, array, function};
use super::tables::Builtin;
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;

/// The comments of a file by where each ends: its start and whether it is a block.
pub struct Comments<'t> {
    pub text: &'t str,
    pub ends: HashMap<u32, (u32, bool)>,
}

/// One tag: its name, its `{type}` when it has one, and the name after the type.
pub struct Tag {
    pub tag: String,
    pub kind: Option<String>,
    pub name: String,
}

pub struct Doc {
    pub tags: Vec<Tag>,
    unsure: bool,
}

/// A type text as the tracker reads it: `None` for no type, `Err` where the engine cannot read it as the plugin does.
pub type Read<'v> = Result<Option<Ty<'v>>, ()>;

fn is_space(character: char) -> bool {
    character.is_whitespace() || character == '\u{feff}'
}

fn is_identifier(character: char) -> bool {
    character.is_alphanumeric() || character == '_' || character == '$'
}

enum Before {
    Comment(u32, bool),
    Paren(u32),
    Keyword(u32),
    Other,
}

impl Comments<'_> {
    /// `getTokenBefore(target, { includeComments: true })`, as much of it as `findJSDocComment` reads.
    fn before(&self, offset: u32) -> Option<Before> {
        let head = &self.text[..offset as usize];
        let trimmed = head.trim_end_matches(is_space);
        if trimmed.is_empty() {
            return None;
        }
        let end = trimmed.len() as u32;
        if let Some((start, block)) = self.ends.get(&end) {
            return Some(Before::Comment(*start, *block));
        }
        if trimmed.ends_with('(') {
            return Some(Before::Paren(end - 1));
        }
        let word_start = trimmed.trim_end_matches(is_identifier).len();
        let word = &trimmed[word_start..];
        let joined = trimmed[..word_start].ends_with(|character: char| character == '.' || character == '#');
        if matches!(word, "const" | "let" | "var") && !joined {
            return Some(Before::Keyword(word_start as u32));
        }
        Some(Before::Other)
    }

    /// `findJSDocComment` of a node: the block comment before it, past `(`, line comments and the `const`, `let` or
    /// `var` of a declarator.
    pub fn find(&self, node: Node) -> Option<String> {
        let mut at = node.start();
        let mut first = true;
        loop {
            match self.before(at)? {
                Before::Keyword(start) if first && node.is("VariableDeclarator") => at = start,
                Before::Paren(start) | Before::Comment(start, false) => at = start,
                Before::Comment(start, true) => {
                    let value = &self.text[start as usize + 2..at_end(self.text, start)];
                    return (value.starts_with('*') && !value.starts_with("**")).then(|| value.to_string());
                }
                Before::Keyword(..) | Before::Other => return None,
            }
            first = false;
        }
    }

    /// Whether the token before an offset, comments passed, is `(`: where `isParenthesized` may hold.
    pub fn paren_before(&self, offset: u32) -> bool {
        let mut at = offset;
        loop {
            match self.before(at) {
                Some(Before::Comment(start, _)) => at = start,
                Some(Before::Paren(_)) => return true,
                _ => return false,
            }
        }
    }
}

fn at_end(text: &str, start: u32) -> usize {
    text[start as usize..]
        .find("*/")
        .map_or(text.len(), |found| start as usize + found)
}

/// The tags of a block's value, a tag being a line that starts with `@` once its `*` is taken off.
/// Lines inside a fenced code part start no tag. A tag whose type or name may follow on the next line makes the block
/// unsure: every tag in it then has a type the engine does not read.
pub fn parse(value: &str) -> Doc {
    let mut tags = Vec::new();
    let mut unsure = false;
    let mut fenced = false;
    for line in value.lines() {
        let line = line.trim_start_matches(is_space);
        let line = line.strip_prefix('*').unwrap_or(line).trim_start_matches(is_space);
        let was_fenced = fenced;
        fenced ^= line.matches("```").count() % 2 == 1;
        let Some(rest) = line
            .strip_prefix('@')
            .filter(|rest| !was_fenced && !rest.starts_with(is_space) && !rest.is_empty())
        else {
            continue;
        };
        let tag_end = rest.find(is_space).unwrap_or(rest.len());
        let (tag, mut rest) = (
            rest[..tag_end].to_string(),
            rest[tag_end..].trim_start_matches(is_space),
        );
        let mut kind = None;
        if rest.starts_with('{') {
            match braced(rest) {
                Some(inner) => {
                    kind = Some(inner.trim().to_string());
                    rest = rest[inner.len() + 2..].trim_start_matches(is_space);
                }
                None => kind = Some("{".to_string()),
            }
        }
        let named = TAGS[0].1.contains(&tag.as_str());
        let typed = named || TAGS.iter().any(|(_, names)| names.contains(&tag.as_str()));
        unsure |= typed && rest.is_empty() && (kind.is_none() || named);
        tags.push(Tag {
            tag,
            kind,
            name: name(rest),
        });
    }
    if unsure {
        for tag in &mut tags {
            tag.kind = Some("{".to_string());
        }
    }
    Doc { tags, unsure }
}

/// The text inside balanced braces at the start, `None` when they do not close on the line.
fn braced(text: &str) -> Option<&str> {
    let mut depth = 0;
    for (at, character) in text.char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&text[1..at]);
                }
            }
            _ => {}
        }
    }
    None
}

/// The name of a tag; a bracketed optional name without its default, or an empty one where the engine is unsure.
fn name(rest: &str) -> String {
    if let Some(inner) = rest.strip_prefix('[') {
        let Some(close) = inner.find(']') else {
            return String::new();
        };
        let inner = &inner[..close];
        return inner.split('=').next().unwrap_or("").trim().to_string();
    }
    rest.split(is_space).next().unwrap_or("").to_string()
}

const TAGS: [(&str, &[&str]); 3] = [
    ("param", &["param", "arg", "argument"]),
    ("returns", &["returns", "return"]),
    ("type", &["type"]),
];

impl Doc {
    fn names(kind: &str) -> &'static [&'static str] {
        TAGS.iter()
            .find(|(name, _)| *name == kind)
            .map_or(&[], |(_, names)| names)
    }

    /// `getTag(name)`: the first tag of the kind.
    pub fn tag(&self, kind: &str) -> Option<&Tag> {
        self.tags
            .iter()
            .find(|tag| Self::names(kind).contains(&tag.tag.as_str()))
    }

    /// `parseParams().get(path)`: the tag a parameter path names, through dotted names and positions.
    pub fn param(&self, path: &[(Option<String>, Option<usize>)]) -> Option<&Tag> {
        let mut roots: Vec<Param> = Vec::new();
        for tag in self
            .tags
            .iter()
            .filter(|tag| Self::names("param").contains(&tag.tag.as_str()))
        {
            let parts: Vec<String> = tag.name.split('.').map(String::from).collect();
            add(&mut roots, &parts, tag);
        }
        let unsure = self
            .tags
            .iter()
            .find(|tag| self.unsure && Self::names("param").contains(&tag.tag.as_str()));
        get(&roots, path).or(unsure)
    }
}

struct Param<'d> {
    name: Option<String>,
    tag: &'d Tag,
    children: Vec<Param<'d>>,
}

fn add<'d>(params: &mut Vec<Param<'d>>, parts: &[String], tag: &'d Tag) {
    let name = parts.first().cloned().unwrap_or_default();
    if parts.len() > 1
        && let Some(root) = params
            .iter_mut()
            .find(|param| param.name.as_deref() == Some(name.as_str()))
    {
        return add(&mut root.children, &parts[1..], tag);
    }
    params.push(Param {
        name: (!name.is_empty()).then_some(name),
        tag,
        children: Vec::new(),
    });
}

fn get<'d>(params: &[Param<'d>], path: &[(Option<String>, Option<usize>)]) -> Option<&'d Tag> {
    let ((name, index), rest) = path.split_first()?;
    let pick = |param: &Param<'d>| {
        if rest.is_empty() {
            Some(param.tag)
        } else {
            get(&param.children, rest)
        }
    };
    if let Some(name) = name.as_deref().filter(|name| !name.is_empty())
        && let Some(param) = params.iter().find(|param| param.name.as_deref() == Some(name))
    {
        return pick(param);
    }
    params.get((*index)?).and_then(pick)
}

/// `typeTextToTypeInfo` of a tag's type.
pub fn read<'v>(tag: Option<&Tag>) -> Read<'v> {
    let Some(text) = tag.and_then(|tag| tag.kind.as_deref()) else {
        return Ok(None);
    };
    if text.is_empty() {
        return Ok(None);
    }
    if let Some(item) = text.strip_suffix("[]") {
        let item = named(item)?;
        return Ok(Some(array(std::rc::Rc::new(move |_| vec![item.clone()]), false)));
    }
    named(text)
}

/// `typeNameToTypeInfo` of a type that is one name.
fn named<'v>(text: &str) -> Read<'v> {
    if text.is_empty()
        || !text.chars().all(is_identifier)
        || text.starts_with(|character: char| character.is_ascii_digit())
    {
        return Err(());
    }
    Ok(match text {
        "String" | "string" => Some(Ty::Str),
        "Number" | "number" => Some(Ty::Num),
        "Boolean" | "boolean" => Some(Ty::Bool),
        "BigInt" | "bigint" => Some(Ty::BigInt),
        "RegExp" => Some(Ty::RegExp),
        "Array" | "array" => Some(unknown_array()),
        "Function" | "function" => Some(function(Return::Builtin(Builtin::Unknown))),
        "Object" | "object" | "Record" => super::calls::call(Builtin::UnknownObject, &NoTyper, None, &[], false),
        "Map" | "Set" | "Generator" | "Iterable" | "IterableIterator" => return Err(()),
        _ => None,
    })
}

struct NoTyper;

impl<'v> super::data::Typer<'v> for NoTyper {
    fn type_of(&self, _node: Node<'v>) -> Option<Ty<'v>> {
        None
    }
}
