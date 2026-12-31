//! The definitions, imports and tokens of a Java file as `java-reuse` writes them.
use super::{Definition, Definitions};
use crate::java::members::ImportEntry;
use crate::java::tokens;
use serde::Serialize;

#[derive(Serialize)]
struct Token<'a> {
    text: &'a str,
    kind: &'static str,
    line: u32,
}

#[derive(Serialize)]
struct WrittenDefinition<'d, 'a> {
    #[serde(flatten)]
    definition: &'d Definition<'a>,
    tokens: Vec<&'a str>,
    text: String,
}

/// The fields of a file, its sets of names as lists in the order the names come up.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Written<'d, 'a> {
    package_name: &'d str,
    imports: &'d [ImportEntry],
    tokens: Vec<Token<'a>>,
    header_end: usize,
    declared_types: &'d [&'a str],
    member_names: &'d [String],
    definitions: Vec<WrittenDefinition<'d, 'a>>,
}

fn token<'a>(token: &tokens::Token<'a>) -> Token<'a> {
    Token {
        text: token.text,
        kind: token.kind.name(),
        line: token.line,
    }
}

impl<'d, 'a> From<&'d Definitions<'a>> for Written<'d, 'a> {
    fn from(file: &'d Definitions<'a>) -> Written<'d, 'a> {
        let definition = |definition: &'d Definition<'a>| WrittenDefinition {
            definition,
            tokens: file.texts(definition).collect(),
            text: file.text(definition),
        };
        Written {
            package_name: &file.package_name,
            imports: &file.imports,
            tokens: file.tokens.iter().map(token).collect(),
            header_end: file.header_end,
            declared_types: &file.declared_types,
            member_names: &file.member_names,
            definitions: file.definitions.iter().map(definition).collect(),
        }
    }
}
