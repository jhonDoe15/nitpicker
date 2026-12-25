//! `no-comments`: only tool directives that suppress nothing may be comments, plus doc comments on exported API that
//! neither restate the name nor run long. With `jsdocTypes`, JSDoc blocks may hold types only.
use super::{api_node, doc_text, jsdoc, removal};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::{Edit, Fixes};
use crate::typescript::rules::urls::values::SPACE;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

const RULE: &str = "no-comments";
const REMOVABLE: &[&str] = &[
    "comment",
    "internalDocComment",
    "restatingDocComment",
    "typescriptSuppression",
    "eslintSuppression",
    "coverageSuppression",
];

static TYPESCRIPT_SUPPRESSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"@ts-(?:ignore|expect-error|nocheck)(?-u:\b)").expect("pattern"));
static ESLINT_SUPPRESSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"^{SPACE}*eslint-(?:disable|enable)(?-u:\b)")).expect("pattern"));
static COVERAGE_SUPPRESSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^[{}*]*((?i-u:istanbul|c8|v8){SPACE}+(?i-u:ignore)|(?i-u:stryker){SPACE}+(?i-u:disable|restore))(?-u:\b)",
        &SPACE[1..SPACE.len() - 1]
    ))
    .expect("pattern")
});
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("{SPACE}+")).expect("pattern"));
static TOOL_DIRECTIVE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^{SPACE}*(?:eslint(?-u:\b)|prettier-ignore|@ts-check(?-u:\b)|@vitest-environment(?-u:\b)|@jest-environment(?-u:\b)|@jsx(?-u:\b)|@jsxImportSource(?-u:\b)|/{SPACE}*<reference(?-u:\b)|#(?:region|endregion)(?-u:\b))"
    ))
    .expect("pattern")
});

fn message(id: &str, data: Option<&str>, validation: &str) -> String {
    let data = data.unwrap_or("");
    let (data, limit) = data.split_once('/').unwrap_or((data, ""));
    match id {
        "typescriptSuppression" => format!(
            "Fix the type error or narrow the value; TypeScript suppression comments ({data}) are not allowed. To test that a type rejects a value, assert `expectTypeOf(fn).parameter(0).not.toExtend<Value>()`."
        ),
        "eslintSuppression" => "Fix the violation; inline ESLint disables are not allowed.".to_string(),
        "coverageSuppression" => format!(
            "Test this code instead; coverage and mutation ignore comments ({data}) hide untested code. An exception fits only when it truly cannot be tested."
        ),
        "comment" => "Remove the comment and put the intent in code: a descriptive identifier, a named function, or a type. Only non-suppression tool directives may be comments.".to_string(),
        "jsdocProse" => "JSDoc holds types only: remove the description text and put the intent in a descriptive identifier or a named function.".to_string(),
        "jsdocUnsupportedTag" => format!("Remove the JSDoc tag @{data}: JSDoc holds types only (@param, @returns, @type, @typedef, @template, @import)."),
        "jsdocMalformed" => format!("Write the JSDoc tag as `{data}`."),
        "jsdocAnyType" => format!(
            "Do not use `any`, `*` or a bare `?` in a JSDoc type. Use `unknown` and parse it into a specific type at the boundary with {validation}, or write the specific type."
        ),
        "jsdocNullType" => "Use `undefined` for an absent value; `null` and the `?T` and `T?` forms are not allowed in a JSDoc type. Type it as optional with `undefined`.".to_string(),
        "jsdocCast" => format!(
            "Do not assert with a JSDoc cast (`/** @type {{T}} */ (value)`). Narrow the value (a discriminated union check or a {validation} parse) or give it the correct type at its source. `/** @type {{const}} */` is allowed."
        ),
        "restatingDocComment" => format!("This doc comment only restates {data}. Delete it, or say what the name cannot: a unit, a limit, an edge case or why."),
        "longDocComment" => format!(
            "This doc comment's description is {data} lines (limit {limit}). Keep the non-obvious point, a unit, a limit or an edge case, and put the rest in names and types."
        ),
        _ => "Doc comments are allowed only on exported declarations and the members of exported types. Remove this one and put the intent in code: a descriptive identifier, a named function, or a type.".to_string(),
    }
}

fn suppression(value: &str) -> Option<(&'static str, Option<String>)> {
    if let Some(found) = TYPESCRIPT_SUPPRESSION.find(value) {
        return Some(("typescriptSuppression", Some(found.as_str().to_string())));
    }
    if let Some(found) = COVERAGE_SUPPRESSION.captures(value) {
        return Some((
            "coverageSuppression",
            Some(
                SPACES
                    .replace_all(found.get(1).map_or("", |group| group.as_str()), " ")
                    .into_owned(),
            ),
        ));
    }
    ESLINT_SUPPRESSION
        .is_match(value)
        .then_some(("eslintSuppression", None))
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let file = context.file;
    let setting = |key: &str| context.setting(&format!("{RULE}.{key}")) == Some("true");
    let (jsdoc_types, suppressions_only) = (setting("jsdoc-types"), setting("suppressions-only"));
    let validation = context.setting(&format!("{RULE}.validation")).unwrap_or("").to_string();
    let comments = &file.program.comments;
    let mut starts: Option<HashMap<u32, u32>> = None;
    let mut reports: Vec<(u32, u32, String, Option<Edit>)> = Vec::new();
    for comment in comments.iter() {
        let span = comment.content_span();
        let value = file.slice(span.start, span.end);
        let (start, end) = (comment.span.start, comment.span.end);
        let removed = std::cell::OnceCell::new();
        let report = |id: &str, data: Option<&str>| {
            let fix = REMOVABLE
                .contains(&id)
                .then(|| {
                    removed
                        .get_or_init(|| removal::removal(file.text, view.program(), (start, end), value))
                        .clone()
                })
                .flatten();
            (start, end, message(id, data, &validation), fix)
        };
        if let Some((id, data)) = suppression(value) {
            reports.push(report(id, data.as_deref()));
            continue;
        }
        if suppressions_only {
            continue;
        }
        let jsdoc_block = comment.is_block() && value.starts_with('*');
        if jsdoc_types && jsdoc_block {
            let parsed = jsdoc::parse(value);
            for (id, data) in &parsed.problems {
                reports.push(report(id, data.as_ref().map(|(_, text)| text.as_str())));
            }
            let after = api_node::token_after(file.text, comments, comment.span.end);
            if parsed.casts && after.is_some_and(|at| file.text[at as usize..].starts_with('(')) {
                reports.push(report("jsdocCast", None));
            }
            continue;
        }
        if TOOL_DIRECTIVE.is_match(value) {
            continue;
        }
        if !jsdoc_block {
            reports.push(report("comment", None));
            continue;
        }
        let starts = starts.get_or_insert_with(|| api_node::starts(view));
        let node = api_node::token_after(file.text, comments, comment.span.end)
            .and_then(|at| api_node::public_api_node(view, starts, at));
        let Some(node) = node else {
            reports.push(report("internalDocComment", None));
            continue;
        };
        let lines = doc_text::description_lines(value);
        let type_level = api_node::is_type_declaration(node);
        match doc_text::problem(
            api_node::declared_name(node).as_deref(),
            &lines,
            doc_text::tags_have_content(value),
            type_level,
        ) {
            Some(doc_text::Problem::Restating(name)) => reports.push(report("restatingDocComment", Some(&name))),
            Some(doc_text::Problem::Long { lines, limit }) => {
                reports.push(report("longDocComment", Some(&format!("{lines}/{limit}"))))
            }
            None => {}
        }
    }
    for (start, end, text, fix) in reports {
        context.report_fixing(RULE, (start, Some(end)), text, &Fixes::fix(fix.into_iter().collect()));
    }
}
