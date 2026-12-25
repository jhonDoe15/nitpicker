use crate::wording::words;

const COLUMN_STARTS: &[&str] = &["Table", "Entity"];
const UNIQUE: &[&str] = &["unique_key", "unique", "primary_key"];

pub type Built = (String, Vec<Vec<String>>);

fn closing(text: &str) -> Option<usize> {
    let (mut depth, mut is_text, mut is_escaped) = (0_i32, false, false);
    for (at, letter) in text.char_indices() {
        match letter {
            _ if is_escaped => is_escaped = false,
            '\\' if is_text => is_escaped = true,
            '"' => is_text = !is_text,
            '(' if !is_text => depth += 1,
            ')' if !is_text => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

fn links(text: &str) -> Vec<(&str, &str)> {
    let mut found = Vec::new();
    let mut rest = text.trim_start();
    loop {
        while let Some(comment) = rest.strip_prefix("//") {
            rest = comment.split_once('\n').map_or("", |(_, next)| next).trim_start();
        }
        let Some((name, given)) = rest
            .strip_prefix('.')
            .and_then(|link| Some(link.split_at(link.find('(')?)))
        else {
            return found;
        };
        let Some(end) = closing(given) else { return found };
        found.push((name.trim(), given[1..end].trim()));
        rest = given[end + 1..].trim_start();
    }
}

fn name_in(text: &str) -> String {
    if let Some(quoted) = text.split([',', ')']).next().and_then(|first| first.split('"').nth(1)) {
        return quoted.to_string();
    }
    let path = text.split([',', '(', ')', '.']).next().unwrap_or_default();
    let mut parts: Vec<&str> = path.split("::").map(str::trim).collect();
    if parts.len() > 1 && parts.last().is_some_and(|last| COLUMN_STARTS.contains(last)) {
        parts.pop();
    }
    words(parts.last().unwrap_or(&"")).join("_")
}

fn unique_column(text: &str) -> Option<String> {
    let (head, given) = text.trim_start_matches("&mut ").split_once('(')?;
    let end = closing(&text[text.find('(')?..])?;
    let after = &text[text.find('(')? + end + 1..];
    let is_named = head.ends_with("_uniq") || head.starts_with("pk_");
    let is_unique = is_named || links(after).iter().any(|(name, _)| UNIQUE.contains(name));
    is_unique.then(|| name_in(given))
}

fn columns_of(links: &[(&str, &str)]) -> Vec<String> {
    links
        .iter()
        .filter(|(name, _)| *name == "col")
        .map(|(_, given)| name_in(given))
        .collect()
}

fn index_in(given: &str, is_primary: bool) -> Option<Vec<String>> {
    let (_, chain) = given.split_once("Index::create()")?;
    let links = links(chain);
    let is_unique = is_primary || links.iter().any(|(name, _)| *name == "unique" || *name == "primary");
    let is_partial = links.iter().any(|(name, _)| name.contains("where"));
    (is_unique && !is_partial)
        .then(|| columns_of(&links))
        .filter(|columns| !columns.is_empty())
}

pub fn keys_built_in(source: &str) -> Vec<Built> {
    let after = |sign: &'static str| source.match_indices(sign).map(move |(at, _)| &source[at..]);
    let table_in = |links: &[(&str, &str)]| {
        let named = links.iter().find(|(name, _)| *name == "table");
        named.map(|(_, given)| name_in(given)).filter(|name| !name.is_empty())
    };
    let tables = after("Table::create()").filter_map(|text| {
        let links = links(&text["Table::create()".len()..]);
        let keys = links.iter().filter_map(|(name, given)| match *name {
            "col" => unique_column(given).map(|column| vec![column]),
            "index" | "primary_key" => index_in(given, *name == "primary_key"),
            _ => None,
        });
        Some((table_in(&links)?, keys.collect::<Vec<_>>()))
    });
    let indexes = after("Index::create()").filter_map(|text| {
        let links = links(&text["Index::create()".len()..]);
        Some((table_in(&links)?, index_in(text, false).into_iter().collect::<Vec<_>>()))
    });
    let is_told = |key: &Vec<String>| key.iter().any(|column| column != "id");
    tables
        .chain(indexes)
        .map(|(table, keys)| (table, keys.into_iter().filter(is_told).collect()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::keys_built_in;

    fn keys(source: &str) -> Vec<(String, Vec<String>)> {
        let found = keys_built_in(source).into_iter();
        found
            .map(|(table, keys)| (table, keys.iter().map(|key| key.join("+")).collect()))
            .collect()
    }

    #[test]
    fn unique_columns_and_keys_of_a_built_table_are_read() {
        let source = "manager.create_table(Table::create().table(Users::Table).if_not_exists()
            // the key
            .col(ColumnDef::new(Users::Id).big_integer().primary_key())
            .col(&mut ColumnDef::new(Users::EmailAddress).string().default(\"(\").unique_key())
            .col(ColumnDef::new(Users::Name).string())
            .col(string_uniq(Users::Slug).not_null())
            .index(Index::create().name(\"uq\").col(Alias::new(\"team_id\")).col(Users::Name).unique())
            .primary_key(Index::create().col(Users::Org).col(Users::Seat))
            .to_owned())";
        let expected = ["email_address", "slug", "team_id+name", "org+seat"]
            .map(String::from)
            .to_vec();
        assert_eq!(keys(source), [("users".to_string(), expected)]);
    }

    #[test]
    fn a_unique_index_on_its_own_is_read_and_a_partial_or_plain_one_is_not() {
        let start = "Index::create().name(\"a\").table(user_role::Entity).col(user_role::Column::RoleId)";
        let index = |rest: &str| format!("{start}{rest}");
        assert_eq!(
            keys(&index(".unique().to_owned()")),
            [("user_role".to_string(), vec!["role_id".to_string()])]
        );
        assert_eq!(keys(&index(".to_owned()")), [("user_role".to_string(), Vec::new())]);
        assert_eq!(
            keys(&index(".unique().cond_where(live)")),
            [("user_role".to_string(), Vec::new())]
        );
        assert!(keys("Index::create(").is_empty());
    }
}
