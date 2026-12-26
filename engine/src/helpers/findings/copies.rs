use super::layers::{proper, shared_folder};
use super::{Rows, finding};
use crate::helpers::{Answer, Group, Reach, Row};
use serde_json::Value;

const COPY: &str = "helper-copy";
const WORKING: usize = 2;
const LISTED: usize = 4;
const CHECKABLE: &[&str] = &[
    "string", "number", "boolean", "bigint", "symbol", "unknown", "object", "readonly",
];

fn javascript(file: &str) -> bool {
    [".js", ".jsx", ".mjs", ".cjs"].iter().any(|end| file.ends_with(end))
}

fn body(row: &Row, reach: &Reach) -> String {
    let Some(source) = reach.sources.get(row.file.as_str()) else {
        return String::new();
    };
    let lines = source
        .text
        .lines()
        .skip(row.line as usize - 1)
        .take((row.end - row.line) as usize + 1);
    lines.collect::<Vec<_>>().join("\n").replace('"', "'")
}

fn checked(guard: &str, body: &str) -> bool {
    let words: Vec<&str> = guard
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|one| !one.is_empty())
        .collect();
    let known = words.iter().all(|word| CHECKABLE.contains(word) || *word == "Record");
    let tested = |word: &&str| match *word {
        "string" | "number" | "boolean" | "bigint" | "symbol" => body.contains(&format!("'{word}'")),
        "object" => body.contains("'object'"),
        _ => true,
    };
    let record = words.contains(&"Record");
    let list = guard.contains("[]");
    let inside = if record { &words[..0] } else { &words[..] };
    known
        && inside.iter().all(tested)
        && (!record || body.contains("'object'") && body.contains("null") && body.contains("Array.isArray"))
        && (!list || body.contains("Array.isArray") && (words.contains(&"unknown") || body.contains(".every(")))
}

fn worth(row: &Row, reach: &Reach) -> bool {
    let traits = &row.traits;
    let skipped = traits.test || traits.generated || traits.wired || traits.variant || traits.identity;
    let typed = reach.language != "typescript" || javascript(&row.file) || row.parameters.iter().all(Option::is_some);
    let claims = traits
        .guard
        .as_deref()
        .is_some_and(|guard| !checked(guard, &body(row, reach)));
    !skipped && typed && !claims && row.distinct && row.operations + row.reads >= WORKING
}

struct Choice<'r> {
    target: &'r Row,
    copies: Vec<&'r Row>,
}

fn covered(copy: &Row, target: &Row, reach: &Reach) -> bool {
    let module = |row: &Row| reach.modules.owner(&row.file).map(|module| module.dir.as_str());
    reach.language != "rust" && copy.name == target.name && module(copy) == module(target)
}

fn choice<'r>(target: &'r Row, members: &[&'r Row], group: &Group, reach: &Reach) -> Choice<'r> {
    let may = |copy: &Row| {
        let allowed = |call: &&crate::helpers::group::Call| call.from == copy.id && call.helper == target.id;
        group
            .calls
            .iter()
            .find(allowed)
            .is_some_and(|call| matches!(call.answer, Answer::Yes { .. }))
    };
    let copies = members
        .iter()
        .copied()
        .filter(|copy| copy.file != target.file && may(copy) && !covered(copy, target, reach))
        .filter(|copy| proper(reach, &copy.file, &target.file))
        .filter(|copy| javascript(&target.file) || !javascript(&copy.file))
        .filter(|_| {
            reach
                .sources
                .get(target.file.as_str())
                .is_some_and(|source| !source.runs)
        })
        .collect();
    Choice { target, copies }
}

fn best<'r>(group: &Group, rows: &Rows<'r>, reach: &Reach) -> Option<Choice<'r>> {
    let members: Vec<&Row> = group
        .members
        .iter()
        .filter_map(|id| rows.get(id.as_str()).copied())
        .filter(|row| worth(row, reach))
        .collect();
    let rank = |choice: &Choice| {
        let depth = choice.target.file.split('/').count();
        (
            choice.copies.len(),
            shared_folder(&choice.target.file),
            std::cmp::Reverse((depth, choice.target.id.clone())),
        )
    };
    members
        .iter()
        .map(|target| choice(target, &members, group, reach))
        .filter(|choice| !choice.copies.is_empty())
        .max_by_key(rank)
}

fn told(choice: &Choice) -> Option<Value> {
    let (first, others) = choice.copies.split_first()?;
    let target = choice.target;
    let mut message = format!(
        "`{}` has the same body as `{}` in {}, which it can call.",
        first.name, target.name, target.file
    );
    if !others.is_empty() {
        let places = others
            .iter()
            .take(LISTED)
            .map(|row| format!("{}:{}", row.file, row.line));
        let more = others.len().saturating_sub(LISTED);
        let rest = (more > 0).then(|| format!(" and {more} more"));
        let places = places.collect::<Vec<_>>().join(", ");
        message = format!(
            "{message} So can the same body at {places}{}.",
            rest.unwrap_or_default()
        );
    }
    let mut subject: Vec<&str> = choice
        .copies
        .iter()
        .map(|row| row.id.as_str())
        .chain([target.id.as_str()])
        .collect();
    subject.sort_unstable();
    Some(finding(
        (COPY, &first.file, i64::from(first.line)),
        &message,
        &subject.join(" "),
    ))
}

pub fn copies(rows: &Rows, groups: &[Group], reach: &Reach) -> Vec<Value> {
    groups
        .iter()
        .filter(|group| group.exact)
        .filter_map(|group| told(&best(group, rows, reach)?))
        .collect()
}
