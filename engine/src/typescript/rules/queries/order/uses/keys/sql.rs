//! `keys/sql-facts.mts`: the conditions written as SQL text, each joined to the next with AND.
use super::{Fact, Kind, Tables, column_key, is_owned_by};
use crate::typescript::rules::queries::order::texts::cooked;
use crate::typescript::rules::support::view::Node;
use regex::{Regex, RegexBuilder};
use std::sync::LazyLock;

fn pattern(source: &str) -> Regex {
    let spelled = source
        .replace("{s}", r"[\t\n\x0B\x0C\r\p{Z}\x{FEFF}]")
        .replace("{w}", "[0-9A-Za-z_]")
        .replace("{b}", r"(?-u:\b)");
    RegexBuilder::new(&spelled)
        .dot_matches_new_line(true)
        .build()
        .expect("pattern")
}

static NAMED_TEXT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^{s}*(?:({w}+)\.)?({w}+){s}*={s}*(?::{w}+|\?|\$[0-9]+|'[^']*'|[0-9]+){s}*$"));
static UNCLEAR_TEXT: LazyLock<Regex> = LazyLock::new(|| pattern("(?i){b}(?:case|or){b}"));
static WORD_OR_BRACKET: LazyLock<Regex> = LazyLock::new(|| pattern("(?i)'[^']*'|[()]|{b}(?:and|between){b}"));
static IN_BRACKETS: LazyLock<Regex> = LazyLock::new(|| pattern(r"^{s}*\(([^()]*)\){s}*$"));
static SQL_PART: LazyLock<Regex> = LazyLock::new(|| pattern(r#"^(\{[0-9]+\}|"?{w}+"?)([^0-9A-Za-z_].*)?$"#));
static SQL_TEST: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)^(?<operator>=|<>|!=|is{s}+(?:not{s}+)?null{b}|(?:not{s}+)?in{b})(?<operand>.*)$"));
static SQL_VALUE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?i)^{s}*(?:'(?<text>[^']*)'|(?<plain>true|false|[0-9]+)|\{(?<index>[0-9]+)\})(?:::{w}+)?{s}*$")
});

/// `conditionTexts`: the text between the ANDs that stand in no brackets and belong to no BETWEEN.
fn condition_texts(text: &str) -> Vec<&str> {
    let (mut depth, mut start, mut range) = (0, 0, false);
    let mut parts = Vec::new();
    for found in WORD_OR_BRACKET.find_iter(text) {
        match found.as_str() {
            "(" => depth += 1,
            ")" => depth -= 1,
            word if depth != 0 || word.starts_with('\'') => {}
            word => {
                let between = word.eq_ignore_ascii_case("between");
                if !between && !range {
                    parts.push(&text[start..found.start()]);
                    start = found.end();
                }
                range = between;
            }
        }
    }
    parts.push(&text[start..]);
    parts
}

pub struct Parts {
    pub facts: Vec<Fact>,
    pub whole: bool,
}

fn is_space(letter: char) -> bool {
    letter.is_whitespace() || letter == '\u{FEFF}'
}

fn sql_kind(operator: &str) -> Kind {
    match operator {
        "=" => Kind::Value,
        "in" => Kind::Listed,
        "is null" => Kind::Null,
        "is not null" => Kind::Set,
        _ => Kind::NoneOf,
    }
}

struct Sql<'t, 'c, 'a, 's> {
    tables: &'t Tables<'c, 'a, 's>,
    expressions: Vec<Node<'s>>,
}

impl<'s> Sql<'_, '_, '_, 's> {
    fn expression(&self, index: &str) -> Option<Node<'s>> {
        self.expressions.get(index.parse::<usize>().ok()?).copied()
    }

    fn column(&self, text: &str) -> Option<String> {
        match text.strip_prefix('{') {
            Some(index) => self.tables.own_column(self.expression(index.trim_end_matches('}'))),
            None => Some(column_key(&text.replace('"', ""))),
        }
    }

    /// `textsOf`: nothing for text that is no value, and no texts for a value that is not known.
    fn texts(&self, text: &str) -> Option<Vec<String>> {
        let found = SQL_VALUE.captures(text)?;
        if let Some(index) = found.name("index") {
            let expression = self
                .expression(index.as_str())
                .filter(|expression| self.tables.is_value(Some(*expression)))?;
            return Some(self.tables.value_texts(Some(expression)));
        }
        let written = found.name("text").map(|text| text.as_str().to_string());
        Some(vec![written.or_else(|| {
            found.name("plain").map(|plain| plain.as_str().to_ascii_lowercase())
        })?])
    }

    fn list_texts(&self, list: &str) -> Option<Vec<String>> {
        let items: Option<Vec<Vec<String>>> = list.split(',').map(|item| self.texts(item)).collect();
        items.map(|items| items.concat())
    }

    fn fact(&self, part: &str) -> Option<Fact> {
        let part = SQL_PART.captures(part.trim())?;
        let column = self.column(&part[1])?;
        let found = SQL_TEST.captures(part.get(2).map_or("= true", |test| test.as_str().trim()))?;
        let words: Vec<String> = found["operator"]
            .split(is_space)
            .filter(|word| !word.is_empty())
            .map(str::to_ascii_lowercase)
            .collect();
        let kind = sql_kind(&words.join(" "));
        Some(Fact {
            column,
            kind,
            texts: self.operand_texts(&words, &found["operand"])?,
        })
    }

    /// `operandTexts`.
    fn operand_texts(&self, words: &[String], operand: &str) -> Option<Vec<String>> {
        match words.last().map(String::as_str) {
            Some("null") => operand.is_empty().then(Vec::new),
            Some("in") => self.list_texts(IN_BRACKETS.captures(operand)?.get(1)?.as_str()),
            _ => self.texts(operand),
        }
    }
}

/// `sqlFacts`: the parts of a `sql` template.
pub fn sql_facts<'s>(tables: &Tables<'_, '_, 's>, template: Node<'s>) -> Parts {
    let written: String = template
        .nodes("quasis")
        .into_iter()
        .enumerate()
        .map(|(index, quasi)| {
            if index == 0 {
                cooked(quasi)
            } else {
                format!("{{{}}}{}", index - 1, cooked(quasi))
            }
        })
        .collect();
    let text = IN_BRACKETS.captures(&written).map_or(written.as_str(), |found| {
        found.get(1).map_or("", |inner| inner.as_str())
    });
    if UNCLEAR_TEXT.is_match(text) {
        return Parts {
            facts: Vec::new(),
            whole: false,
        };
    }
    let sql = Sql {
        tables,
        expressions: template.nodes("expressions"),
    };
    let read: Vec<Option<Fact>> = condition_texts(text).into_iter().map(|part| sql.fact(part)).collect();
    let whole = read.iter().all(Option::is_some);
    Parts {
        facts: read.into_iter().flatten().collect(),
        whole,
    }
}

/// `textFacts`: `u.code = :code AND ...`.
pub fn text_facts(tables: &Tables, text: &str) -> Vec<Fact> {
    if UNCLEAR_TEXT.is_match(text) {
        return Vec::new();
    }
    let parts = condition_texts(text)
        .into_iter()
        .filter_map(|part| NAMED_TEXT.captures(part));
    let own = parts.filter(|found| is_owned_by(found.get(1).map(|owner| owner.as_str()), tables.wanted.as_deref()));
    own.map(|found| Fact {
        column: column_key(&found[2]),
        kind: Kind::Value,
        texts: Vec::new(),
    })
    .collect()
}
