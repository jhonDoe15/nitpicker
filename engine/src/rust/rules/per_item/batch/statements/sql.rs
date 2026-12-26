use crate::rust::rules::per_item::batch::Statement;
use crate::rust::rules::per_item::queries::queried;
use crate::rust::rules::per_item::shape::within;
use crate::rust::rules::support::{View, arguments, declaration};

const ELSEWHERE: &[&str] = &[
    "information_schema",
    "pg_",
    "sqlite_",
    "current_setting",
    "set_config",
    "nextval",
    "migration",
];
const LOCKED: &[&str] = &[
    " limit ",
    " for update",
    " for no key update",
    " for share",
    " for key share",
    "skip locked",
];
const PER_ITEM: &[&str] = &["!=", "not (", "@@", " % "];
const MARKERS: &[&str] = &["cursor", "checkpoint", "watermark", "offset", "progress"];
const RANGES: &[&str] = &[
    "<",
    ">",
    " between ",
    " like ",
    " ilike ",
    "~",
    " any(",
    " any (",
    " in (",
];

fn literal(view: &View, node: u32) -> Option<String> {
    let found = view
        .below(node)
        .find(|inner| matches!(view.kind(*inner), "string_literal" | "raw_string_literal"))?;
    Some(
        view.text(found)
            .trim_start_matches(['r', '#', '"'])
            .trim_end_matches(['"', '#'])
            .to_string(),
    )
}

fn named(view: &View, node: u32) -> Option<u32> {
    let name = view.below(node).find(|inner| view.kind(*inner) == "identifier")?;
    if let Some(held) = declaration(view, name, view.text(name)) {
        return view.field(held, "value");
    }
    view.all().find(|item| {
        view.kind(*item) == "const_item"
            && view
                .field(*item, "name")
                .is_some_and(|at| view.text(at) == view.text(name))
    })
}

pub fn written(view: &View, node: u32) -> Option<String> {
    literal(view, node).or_else(|| literal(view, named(view, node)?))
}

pub fn text(view: &View, links: &[u32]) -> Option<String> {
    let link = links.iter().copied().find(|link| queried(view, *link))?;
    let checked = view.kind(link) == "macro_invocation";
    match view.field(link, "arguments") {
        Some(given) => written(view, given),
        None => literal(view, link).filter(|sql| !(checked && sql.contains('?'))),
    }
}

fn names(view: &View, node: u32) -> Vec<String> {
    let mut found = Vec::new();
    for inner in view.below(node) {
        match view.kind(inner) {
            "identifier" => found.push(view.text(inner).to_string()),
            "string_literal" | "raw_string_literal" => {
                let held = view
                    .text(inner)
                    .split('{')
                    .skip(1)
                    .filter_map(|part| part.split(['}', ':']).next());
                found.extend(held.filter(|name| !name.is_empty()).map(str::to_string));
            }
            _ => {}
        }
    }
    found
}

fn settled_in(view: &View, scope: u32, node: u32, steps: usize) -> bool {
    names(view, node)
        .into_iter()
        .filter_map(|name| declaration(view, node, &name))
        .any(|held| {
            let fixed = view.kind(held) == "let_declaration" && !view.text(held).starts_with("let mut ");
            match view.field(held, "value").filter(|_| fixed && steps > 0) {
                Some(value) => settled_in(view, scope, value, steps - 1),
                None => within(view, scope, held),
            }
        })
}

pub fn given(view: &View, links: &[u32]) -> Option<u32> {
    let link = links.iter().copied().find(|link| queried(view, *link))?;
    arguments(view, link).first().copied()
}

pub fn differs_in(view: &View, scope: u32, given: u32) -> bool {
    settled_in(view, scope, given, 4)
}

pub fn table(sql: &str) -> Option<&str> {
    let verbs = ["insert into ", "delete from ", "update ", "replace into "];
    let rest = verbs.iter().find_map(|verb| sql.strip_prefix(verb));
    rest.or_else(|| sql.split_once(" from ").map(|(_, rest)| rest))?
        .split([' ', '(', ','])
        .next()
}

pub fn marks_progress(sql: &str) -> bool {
    !sql.starts_with("select ")
        && table(sql).is_some_and(|table| MARKERS.iter().any(|word| table.contains(word)) || table.ends_with("roles"))
}

fn compared(clause: &str) -> bool {
    let bare: String = clause.chars().filter(|letter| !letter.is_whitespace()).collect();
    ["=$", "=?", "=(?", "=($"].iter().any(|form| bare.contains(form))
}

fn placeholder(clause: &str) -> bool {
    clause.contains(['$', '?'])
}

pub fn plain(written: &str) -> String {
    let spaced = written.replace("\\n", " ").replace('\\', " ");
    format!(
        "{} ",
        spaced
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase()
    )
}

pub fn shape(written: &str) -> Option<Statement> {
    let sql = plain(written);
    let several = sql.trim_end().trim_end_matches(';').contains(';');
    if several || marks_progress(&sql) || ELSEWHERE.iter().chain(LOCKED).any(|word| sql.contains(word)) {
        return None;
    }
    if sql.starts_with("insert into ") {
        let one_row = sql.contains("values") && !sql.contains("select ") && !sql.contains("clock_timestamp");
        return (one_row && placeholder(&sql)).then_some(Statement::Insert);
    }
    let (head, condition) = sql.split_once(" where ")?;
    if !compared(condition) || RANGES.iter().chain(PER_ITEM).any(|word| condition.contains(word)) {
        return None;
    }
    if sql.starts_with("select ") {
        return Some(Statement::Lookup);
    }
    let adds = head.contains(" + ") || head.contains(" - ");
    let constant = sql.starts_with("update ") && !placeholder(head) && !adds;
    (constant || sql.starts_with("delete from ")).then_some(Statement::Change)
}
