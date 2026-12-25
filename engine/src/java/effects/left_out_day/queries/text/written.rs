use super::{Bound, joined};
use regex::{Captures, Regex};
use std::sync::LazyLock;

const PARAMETER: &str = r":\w+(?:\.\w+)*|\?\d+";
const COLUMN: &str = r#"[A-Za-z_"`\[][\w."`\]]*"#;
const WORDS: &[&str] = &[
    "not", "and", "or", "where", "on", "when", "then", "else", "having", "between", "interval",
];
static BETWEEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?i)({COLUMN})\s+between\s+({PARAMETER})\s+and\s+({PARAMETER})"
    ))
    .expect("pattern")
});
static COMPARED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"({COLUMN})\s*(>=|<=|>|<)\s*({PARAMETER})")).expect("pattern"));
static TURNED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"({PARAMETER})\s*(>=|<=|>|<)\s*({COLUMN})")).expect("pattern"));
static TABLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)\b(?:from|join|update)\s+([\w."`\[\]]+)(?:\s+(?:as\s+)?(\w+))?"#).expect("pattern")
});
static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"'[^']*'").expect("pattern"));
static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"</?[A-Za-z][^>]*>").expect("pattern"));
static TURNED_ROUND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bnot\s*\(?\s*$").expect("pattern"));

#[derive(Debug, Clone, PartialEq)]
pub struct Compared {
    pub column: String,
    pub bound: Bound,
    pub parameter: String,
    pub at: usize,
    pub group: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub name: String,
    pub alias: Option<String>,
}

pub fn clean(text: &str) -> String {
    let script = text.contains("<script");
    let text = if script {
        TAG.replace_all(text, " ").into_owned()
    } else {
        text.to_string()
    };
    let text = [("<![CDATA[", " "), ("]]>", " "), ("&lt;", "<"), ("&gt;", ">")]
        .iter()
        .fold(text, |text, (from, to)| text.replace(from, to));
    QUOTED.replace_all(&text, "''").into_owned()
}

pub fn tables(text: &str) -> Vec<Table> {
    let one = |found: Captures| Table {
        name: found[1].trim_matches(['"', '`', '[', ']']).to_string(),
        alias: found.get(2).map(|alias| alias.as_str().to_string()),
    };
    TABLE.captures_iter(text).map(one).collect()
}

fn bound(comparison: &str) -> Bound {
    match comparison {
        ">" | ">=" => Bound::First,
        other => Bound::Last {
            included: other == "<=",
        },
    }
}

fn whole(text: &str, start: usize, end: usize) -> bool {
    let before = text[..start].trim_end();
    let next = text[end..].trim_start();
    let touches = text[..start].ends_with([':', '.', '#', '$', '{']);
    !touches
        && !before.ends_with(['+', '-', '*', '/', '|'])
        && !next.starts_with(['+', '-', '*', '/', '|', ':', '(', '.'])
        && !TURNED_ROUND.is_match(before)
}

pub fn compared(text: &str) -> Vec<Compared> {
    let mut found = Vec::new();
    let mut add = |column: &str, bound: Bound, parameter: &str, place: regex::Match| {
        if !WORDS.contains(&column.to_ascii_lowercase().as_str()) && whole(text, place.start(), place.end()) {
            let (column, parameter) = (column.to_string(), parameter.to_string());
            found.push(Compared {
                column,
                bound,
                parameter,
                at: place.start(),
                group: 0,
            });
        }
    };
    for one in BETWEEN.captures_iter(text) {
        let place = one.get(0).expect("match");
        add(&one[1], Bound::First, &one[2], place);
        add(&one[1], Bound::Last { included: true }, &one[3], place);
    }
    for one in COMPARED.captures_iter(text) {
        add(&one[1], bound(&one[2]), &one[3], one.get(0).expect("match"));
    }
    for one in TURNED.captures_iter(text) {
        let turned = one[2].replace('<', "g").replace('>', "<").replace('g', ">");
        add(&one[3], bound(&turned), &one[1], one.get(0).expect("match"));
    }
    joined::group(text, &mut found);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLOSED: Bound = Bound::Last { included: true };

    fn read(text: &str) -> Vec<(String, Bound, String)> {
        compared(&clean(text))
            .into_iter()
            .map(|one| (one.column, one.bound, one.parameter))
            .collect()
    }

    fn one(column: &str, bound: Bound, parameter: &str) -> (String, Bound, String) {
        (column.into(), bound, parameter.into())
    }

    #[test]
    fn ranges_in_text() {
        let pair = [one("p.paidAt", Bound::First, ":from"), one("p.paidAt", CLOSED, ":to")];
        assert_eq!(read("where p.paidAt between :from and :to order by p.id"), pair);
        assert_eq!(
            read("where (:from is null or p.paidAt >= :from) and (:to is null or p.paidAt <= :to)"),
            pair
        );
        assert_eq!(read("where :to >= p.paidAt"), pair[1..]);
        assert_eq!(
            read("<script>where a <if test='x'>and p.paidAt &lt;= :to</if></script>"),
            pair[1..]
        );
        let open = Bound::Last { included: false };
        assert_eq!(read("where p.paidAt < :to"), [one("p.paidAt", open, ":to")]);
    }

    #[test]
    fn a_column_or_a_parameter_that_is_changed() {
        for text in [
            "date(paid_at) between :from and :to",
            "paid_at not between :from and :to",
            "not (paid_at between :from and :to)",
            "paid_at::date <= :to",
            "paid_at <= :to + interval '1 day'",
            "paid_at <= :to::date + 1",
            ":to >= date(paid_at)",
            "paid_at <= date_add(:to, interval 1 day)",
            "cast(p.paidAt as date) <= :to",
        ] {
            let ends: Vec<_> = read(text)
                .into_iter()
                .filter(|(_, bound, _)| *bound != Bound::First)
                .collect();
            assert_eq!(ends, [], "{text}");
        }
    }

    #[test]
    fn tables_and_their_other_names() {
        let found = tables("select p from Payment p join p.order as o where p.id = 1");
        let alias = |name: &str| Some(name.to_string());
        assert_eq!(
            found[0],
            Table {
                name: "Payment".into(),
                alias: alias("p")
            }
        );
        assert_eq!(
            found[1],
            Table {
                name: "p.order".into(),
                alias: alias("o")
            }
        );
    }
}
