use super::super::values::names::{plain, versions_a_row};
use crate::java::effects::stale::bulk::split;
use regex::Regex;
use std::sync::LazyLock;

static UPDATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)^\s*update\s+([\w."`]+)(?:\s+as)?(?:\s+(\w+))?\s+set\s+(.*?)(?:\s+where\s+(.*?))?[\s;]*$"#)
        .expect("pattern")
});
static SELECT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)^\s*select\s+(.*?)\s+from\s+([\w."`]+)(?:\s+as)?(?:\s+(\w+))??(?:\s+where\s+(.*?))?[\s;]*$"#)
        .expect("pattern")
});
static LOCKS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bfor\s+(?:no\s+key\s+)?(?:update|share|key\s+share)\b|\block\s+in\s+share\s+mode\b|\bupdlock\b")
        .expect("pattern")
});
static OTHER_LOCKS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)advisory\w*lock|\bget_lock\s*\(|\block\s+tables?\b").expect("pattern"));
static TAIL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)\s+(?:for\s+\w+|order\s+by|limit|lock\s+in)\b.*$").expect("pattern"));
static COMPARED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?s)^([\w."`]+|\S+)\s*(=|<=|>=|<>|!=|<|>)\s*([\w."`]+|\S+)$"#).expect("pattern"));
static SET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?s)^([\w."`]+)\s*=\s*(.*)$"#).expect("pattern"));
static MYBATIS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"#\{\s*([\w.]+)\s*(?:,[^}]*)?\}").expect("pattern"));
static PARAMETER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?::[\w.]+|\?\d+)$").expect("pattern"));
static LITERAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:-?\d+|'[^']*'|true|false)$").expect("pattern"));
static COLUMN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^[A-Za-z_"`][\w."`]*$"#).expect("pattern"));

#[derive(Debug, Clone, PartialEq)]
pub enum Written {
    Parameter(String),
    Literal(String),
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Test {
    Equal,
    Limit,
    Other,
}

#[derive(Debug, Clone)]
pub struct Condition {
    pub column: Option<String>,
    pub test: Test,
    pub value: Written,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct Set {
    pub column: String,
    pub name: String,
    pub value: Written,
}

#[derive(Debug, Clone, Default)]
pub struct Statement {
    pub table: String,
    pub sets: Vec<Set>,
    pub column: Option<String>,
    pub conditions: Vec<Condition>,
    pub unclear: bool,
}

pub fn locks_rows(text: &str) -> bool {
    LOCKS.is_match(text)
}

pub fn locks_otherwise(text: &str) -> bool {
    OTHER_LOCKS.is_match(text)
}

pub fn numbered(text: &str) -> String {
    let named = MYBATIS.replace_all(text, ":$1");
    let (mut out, mut count, mut quoted) = (String::new(), 0, false);
    let mut letters = named.chars().peekable();
    while let Some(letter) = letters.next() {
        quoted ^= letter == '\'';
        out.push(letter);
        if letter == '?' && !quoted && !letters.peek().is_some_and(char::is_ascii_digit) {
            count += 1;
            out.push_str(&count.to_string());
        }
    }
    out
}

pub fn parameters(text: &str) -> Vec<String> {
    MYBATIS
        .captures_iter(text)
        .map(|found| format!(":{}", &found[1]))
        .collect()
}

fn written(text: &str) -> Written {
    let text = text.trim();
    if PARAMETER.is_match(text) {
        return Written::Parameter(text.to_string());
    }
    if LITERAL.is_match(&text.to_ascii_lowercase()) {
        Written::Literal(text.to_string())
    } else {
        Written::Other
    }
}

fn condition(text: &str) -> Condition {
    let mut bare = text.trim();
    while let Some(inner) = bare.strip_prefix('(').and_then(|rest| rest.strip_suffix(')')) {
        bare = inner.trim();
    }
    let other = || Condition {
        column: None,
        test: Test::Other,
        value: Written::Other,
        text: bare.to_string(),
    };
    let Some(found) = COMPARED.captures(bare) else {
        return other();
    };
    let test = if &found[2] == "=" { Test::Equal } else { Test::Limit };
    let is_column = |text: &str| COLUMN.is_match(text) && written(text) == Written::Other;
    let (left, right) = (&found[1], &found[3]);
    let (column, value) = match (is_column(left), is_column(right)) {
        (true, false) => (left, right),
        (false, true) => (right, left),
        _ => return other(),
    };
    Condition {
        column: Some(plain(column)),
        test,
        value: written(value),
        text: bare.to_string(),
    }
}

fn conditions(text: Option<&str>, statement: &mut Statement) {
    let Some(text) = text else { return };
    statement.unclear |= split(text, "or").len() > 1;
    statement.conditions = split(text, "and").into_iter().map(condition).collect();
}

fn dynamic(text: &str) -> bool {
    text.contains("${") || text.contains("#{") || text.contains('<') && text.contains("</")
}

impl Statement {
    pub fn update(text: &str) -> Option<Statement> {
        let text = numbered(text);
        let found = UPDATE.captures(&text)?;
        let mut statement = Statement {
            table: found[1].to_string(),
            unclear: dynamic(&text),
            ..Statement::default()
        };
        for part in split(&found[3], ",") {
            let set = SET.captures(part.trim())?;
            let name = set[1]
                .rsplit('.')
                .next()
                .unwrap_or_default()
                .trim_matches(['"', '`'])
                .to_string();
            statement.sets.push(Set {
                column: plain(&set[1]),
                name,
                value: written(&set[2]),
            });
        }
        conditions(found.get(4).map(|text| text.as_str()), &mut statement);
        Some(statement)
    }

    pub fn select(text: &str) -> Option<Statement> {
        let text = numbered(text);
        let text = TAIL.replace(&text, "");
        let found = SELECT.captures(&text)?;
        let mut statement = Statement {
            table: found[2].to_string(),
            unclear: dynamic(&text),
            ..Statement::default()
        };
        let column = found[1].trim();
        let own = column != found.get(3).map_or("", |alias| alias.as_str());
        statement.column = (own && COLUMN.is_match(column)).then(|| plain(column));
        conditions(found.get(4).map(|text| text.as_str()), &mut statement);
        Some(statement)
    }
}

impl Statement {
    pub fn limit(&self, column: &str) -> Option<bool> {
        let of = |name: &str| {
            self.conditions
                .iter()
                .filter(|one| one.names(name))
                .map(|one| one.test)
                .collect::<Vec<_>>()
        };
        let compared = self
            .conditions
            .iter()
            .any(|one| one.column.as_deref().is_none_or(versions_a_row));
        let claimed = self
            .sets
            .iter()
            .any(|set| set.column != column && !of(&set.column).is_empty());
        let tests = of(column);
        let only_limits = tests.iter().all(|test| *test == Test::Limit);
        (!compared && !claimed && only_limits).then_some(!tests.is_empty())
    }
}

impl Condition {
    pub fn names(&self, column: &str) -> bool {
        self.column.as_deref() == Some(column)
            || self
                .text
                .split(|letter: char| !(letter.is_alphanumeric() || "_.".contains(letter)))
                .any(|word| !word.is_empty() && plain(word) == column)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_of_one_row() {
        let text = "update Account a set a.credits = :credits, a.name = 'x' where a.id = :id and a.credits >= :amount";
        let found = Statement::update(text).expect("update");
        assert_eq!((found.table.as_str(), found.unclear), ("Account", false));
        assert_eq!(
            (found.sets[0].column.as_str(), found.sets[0].name.as_str()),
            ("credits", "credits")
        );
        assert_eq!(found.sets[0].value, Written::Parameter(":credits".into()));
        assert_eq!(found.sets[1].value, Written::Literal("'x'".into()));
        let tests: Vec<_> = found
            .conditions
            .iter()
            .map(|one| (one.column.as_deref(), one.test))
            .collect();
        assert_eq!(tests, [(Some("id"), Test::Equal), (Some("credits"), Test::Limit)]);
    }

    #[test]
    fn parameters_of_sql_and_mappers() {
        let sql = Statement::update("update account set credits = ? where user_id = ?").expect("update");
        assert_eq!(sql.sets[0].value, Written::Parameter("?1".into()));
        assert_eq!(sql.conditions[0].value, Written::Parameter("?2".into()));
        assert_eq!(sql.conditions[0].column.as_deref(), Some("userid"));
        let mapper =
            Statement::update("update quota set credits = credits - #{amount,jdbcType=INTEGER}").expect("update");
        assert_eq!(mapper.sets[0].value, Written::Other);
    }

    #[test]
    fn a_select_of_one_number() {
        let found = Statement::select("select a.credits from Account a where a.id = :id").expect("select");
        assert_eq!(
            (found.table.as_str(), found.column.as_deref()),
            ("Account", Some("credits"))
        );
        assert_eq!(found.conditions[0].column.as_deref(), Some("id"));
        let locked = Statement::select("select credits from account where id = ? for update").expect("select");
        assert_eq!(locked.conditions.len(), 1);
        assert_eq!(
            Statement::select("select a from Account a where a.id = :id")
                .expect("select")
                .column,
            None
        );
        assert_eq!(
            Statement::select("select sum(credits) from account")
                .expect("select")
                .column,
            None
        );
    }

    #[test]
    fn statements_that_do_not_show_their_row() {
        assert!(
            Statement::update("update a set x = ? where id = ? or y = 1")
                .expect("update")
                .unclear
        );
        assert!(
            Statement::update("update a set x = ? where ${row}")
                .expect("update")
                .unclear
        );
        assert!(locks_rows("select * from a where id = ? FOR UPDATE") && !locks_rows("select for_update from a"));
        assert!(locks_otherwise("select pg_advisory_xact_lock(?)"));
    }
}
