//! `declaredEnvironment`: the environment a test file asks for, by directive comment or by a registering import.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::{Node, View};
use crate::typescript::rules::test_runtime::production_runtime::sources_of_statement;
use crate::typescript::rules::urls::values::SPACE;
use regex::Regex;
use std::sync::LazyLock;

static DIRECTIVE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"@(vitest|jest)-environment{SPACE}+((?-u:[\w-])+)(?-u:\b)")).expect("pattern")
});
static REGISTRARS: LazyLock<[(Regex, &'static str); 3]> = LazyLock::new(|| {
    [
        (Regex::new(r"^global-jsdom(?:/|$)").expect("pattern"), "jsdom"),
        (Regex::new(r"^jsdom-global(?:/|$)").expect("pattern"), "jsdom"),
        (
            Regex::new(r"^@happy-dom/global-registrator(?:/|$)").expect("pattern"),
            "happy-dom",
        ),
    ]
});

pub struct Declared {
    pub directive: String,
    pub name: String,
    pub is_directive: bool,
    /// The comment or statement the finding is reported on.
    pub span: Option<(u32, u32)>,
    /// Where the environment's name is written, in a directive.
    pub name_range: Option<(u32, u32)>,
}

pub fn registered_environment(specifier: &str) -> Option<&'static str> {
    REGISTRARS
        .iter()
        .find(|(pattern, _)| pattern.is_match(specifier))
        .map(|(_, name)| *name)
}

fn registered_in_file(program: Node) -> Option<Declared> {
    program.nodes("body").into_iter().find_map(|statement| {
        let specifier = sources_of_statement(statement)
            .into_iter()
            .find(|source| registered_environment(source).is_some())?;
        let name = registered_environment(&specifier)?;
        Some(Declared {
            directive: specifier,
            name: name.to_string(),
            is_directive: false,
            span: Some((statement.start(), statement.end())),
            name_range: None,
        })
    })
}

pub fn declared_environment(context: &Context, view: &View, runner: &str) -> Option<Declared> {
    let found = matches!(runner, "vitest" | "jest")
        .then(|| DIRECTIVE.captures(context.file.text))
        .flatten();
    let Some(found) = found else {
        return registered_in_file(view.program());
    };
    let (whole, tool, name) = (found.get(0)?, found.get(1)?, found.get(2)?);
    let comment = context
        .file
        .program
        .comments
        .iter()
        .find(|comment| comment.span.start as usize <= whole.start() && whole.start() < comment.span.end as usize);
    Some(Declared {
        directive: format!("@{}-environment", tool.as_str()),
        name: name.as_str().to_string(),
        is_directive: true,
        span: comment
            .map(|comment| (comment.span.start, comment.span.end))
            .or_else(|| {
                let hashbang = context.file.program.hashbang.as_ref()?;
                (hashbang.span.start as usize <= whole.start() && whole.start() < hashbang.span.end as usize)
                    .then_some((hashbang.span.start, hashbang.span.end))
            }),
        name_range: Some((name.start() as u32, name.end() as u32)),
    })
}
