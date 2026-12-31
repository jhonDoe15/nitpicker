use fancy_regex::Regex as Backtracking;
use regex::Regex;

use super::source::{Model, Source};
use super::uses;

const SPRING_REPOSITORIES: [&str; 6] = [
    "Repository",
    "CrudRepository",
    "ListCrudRepository",
    "PagingAndSortingRepository",
    "ListPagingAndSortingRepository",
    "JpaRepository",
];

pub struct Target<'a> {
    pub entity: &'a str,
    pub field: &'a str,
    pub table: &'a str,
}

pub struct Repository<'a> {
    pub name: String,
    pub source: &'a Source,
}

fn filters_derived(method: &str, field: &str) -> Option<bool> {
    if Regex::new("^(?:count|exists)[A-Za-z0-9_]*By").ok()?.is_match(method) {
        return Some(true);
    }
    let predicate =
        Regex::new("^(?:find|read|get|query|search|stream|delete|remove)[A-Za-z0-9_]*?By([A-Za-z0-9_]+)$").ok()?;
    let conditions = predicate
        .captures(method)
        .map_or("", |found| found.get(1).map_or("", |all| all.as_str()));
    let conditions = conditions.find("OrderBy").map_or(conditions, |at| &conditions[..at]);
    let mut letters = field.chars();
    let capitalized: String = letters
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .chain(letters)
        .collect();
    let filtered = Regex::new(&format!(
        "(?:^|And)(?:Id|{}(?:_?Id)?)(?:Equals|Is)?(?:$|And)",
        regex::escape(&capitalized)
    ))
    .ok()?;
    Some(!Regex::new("Or[A-Z]").ok()?.is_match(conditions) && filtered.is_match(conditions))
}

/// The patterns that read a query for one entity, compiled once for all of its literals.
pub struct Query {
    joined: Regex,
    root: Backtracking,
    clause: Regex,
    either: Regex,
    field: String,
}

impl Query {
    pub fn of(target: &Target) -> Option<Query> {
        let name = regex::escape(target.entity);
        let joined = format!(r"(?i)(?:(?-u:\b)join\s+|,\s*)(?:[A-Za-z0-9_.]*\.)?{name}\s+[A-Za-z0-9_]");
        let root = [
            r"(?<![A-Za-z0-9_])(?:from|FROM|From)\s+(?:[A-Za-z0-9_.]*\.)?",
            &name,
            r"(?![A-Za-z0-9_])(?:\s+(?:as\s+|AS\s+)?(?!(?:where|WHERE)(?![A-Za-z0-9_]))([A-Za-z0-9_]+))?",
        ]
        .concat();
        Some(Query {
            joined: Regex::new(&joined).ok()?,
            root: Backtracking::new(&root).ok()?,
            clause: Regex::new(r"(?i)(?-u:\b)where(?-u:\b)((?s:.*))").ok()?,
            either: Regex::new(r"(?i)(?-u:\b)or(?-u:\b)").ok()?,
            field: regex::escape(target.field),
        })
    }

    pub fn is_unfiltered(&self, query: &str) -> Option<bool> {
        if self.joined.is_match(query) {
            return Some(true);
        }
        let Some(root) = self.root.captures(query).ok()? else {
            return Some(false);
        };
        let condition = self
            .clause
            .captures(query)
            .and_then(|found| found.get(1))
            .map_or("", |all| all.as_str());
        let alias = root
            .get(1)
            .map_or_else(String::new, |alias| format!(r"{}\.", regex::escape(alias.as_str())));
        let bound = format!(r"(?i)(?<![A-Za-z0-9_.]){alias}{}(?:\.id)?\s*=\s*[:?]", self.field);
        let bound = Backtracking::new(&bound).ok()?;
        Some(self.either.is_match(condition) || !bound.is_match(condition).ok()?)
    }
}

fn declared_query_is_safe(annotations: &str, method: &str, target: &Target, query: &Query) -> Option<bool> {
    if !Regex::new(r"@(?:[A-Za-z0-9_.]*\.)?Query(?-u:\b)")
        .ok()?
        .is_match(annotations)
    {
        return filters_derived(method, target.field);
    }
    let text = uses::literals(annotations).join(" ");
    if text.is_empty() {
        return Some(false);
    }
    Some(!query.is_unfiltered(&text.replace('"', " "))?)
}

fn last_segment(text: &str) -> &str {
    text.rsplit('.').next().unwrap_or(text)
}

fn repositories_of<'a>(source: &'a Source, target: &Target) -> Option<Option<Vec<Repository<'a>>>> {
    let supertype = Regex::new(r"([A-Za-z0-9_.]+)\s*(?:<((?:[^<>]|<[^<>]*>)*)>)?").ok()?;
    let mut found = Vec::new();
    for clause in uses::SUPERTYPES.captures_iter(&source.text) {
        let supertypes: Vec<(&str, &str)> = supertype
            .captures_iter(clause.get(2)?.as_str())
            .map(|parts| {
                let arguments = parts.get(2).map_or("", |all| all.as_str());
                let first = arguments.split(',').next().unwrap_or_default().trim();
                (
                    last_segment(parts.get(1).map_or("", |all| all.as_str())),
                    last_segment(first),
                )
            })
            .collect();
        if !supertypes.iter().any(|(_, argument)| *argument == target.entity) {
            continue;
        }
        if !supertypes.iter().all(|(name, _)| SPRING_REPOSITORIES.contains(name)) {
            return Some(None);
        }
        found.push(Repository {
            name: clause[1].to_owned(),
            source,
        });
    }
    Some(Some(found))
}

fn methods_are_filtered(repository: &Repository, target: &Target, query: &Query) -> Option<bool> {
    let text = &repository.source.text;
    let header = Regex::new(&format!(
        r"(?-u:\b)interface\s+{}(?-u:\b)[^{{]*\{{",
        regex::escape(&repository.name)
    ))
    .ok()?;
    let Some(header) = header.find(text) else {
        return Some(false);
    };
    if text.contains("RepositoryRestResource") {
        return Some(false);
    }
    let annotations = r#"(?:^|[;{}])((?:\s*@(?>[A-Za-z0-9_.]+)(?:\s*\((?:[^()"]|"(?:[^"\\]|\\[^\n\r\x{2028}\x{2029}])*"|\([^()]*\))*\))?)*)"#;
    let signature = r"[^;{}()=@]+?(?<![A-Za-z0-9_])([A-Za-z0-9_]+)\s*\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\)[^;{}]*;";
    let method = Backtracking::new(&format!("{annotations}{signature}")).ok()?;
    for found in method.captures_iter(&text[header.end() - 1..]) {
        let found = found.ok()?;
        let annotations = found.get(1).map_or("", |all| all.as_str());
        if !declared_query_is_safe(annotations, found.get(2).map_or("", |all| all.as_str()), target, query)? {
            return Some(false);
        }
    }
    Some(true)
}

pub fn reads_only_filtered(model: &Model, target: &Target) -> Option<bool> {
    let checks = uses::Checks::of(target)?;
    let query = Query::of(target)?;
    let (name, table) = (target.entity.to_ascii_lowercase(), target.table.to_ascii_lowercase());
    let mut repositories = Vec::new();
    for source in &model.sources {
        if source.unfinished_query || source.file.ends_with(".kt") && source.text.contains(target.entity) {
            return Some(false);
        }
        if !source.lower.contains(&name) && !source.lower.contains(&table) {
            continue;
        }
        let Some(declared) = repositories_of(source, target)? else {
            return Some(false);
        };
        let literals = uses::literals(&source.text);
        if checks.names_entity(source, &literals) || checks.used_directly(source) {
            return Some(false);
        }
        for literal in literals {
            if query.is_unfiltered(literal)? {
                return Some(false);
            }
        }
        repositories.extend(declared);
    }
    for repository in &repositories {
        if !methods_are_filtered(repository, target, &query)? || uses::read_in_bulk(repository, &model.sources)? {
            return Some(false);
        }
    }
    Some(true)
}
