use super::{EXTERN, tokens, word};

const MACRO: &str = "table";
const OPENS: &[&str] = &["{", "(", "["];
const CLOSES: &[&str] = &["}", ")", "]"];

fn after_group(tokens: &[String]) -> &[String] {
    let mut depth = 0;
    let end = tokens.iter().position(|token| {
        depth += i32::from(OPENS.contains(&token.as_str())) - i32::from(CLOSES.contains(&token.as_str()));
        depth == 0
    });
    end.map_or(&[], |end| &tokens[end + 1..])
}

fn after_preamble(mut body: &[String]) -> &[String] {
    loop {
        body = match body.first().map(String::as_str) {
            Some("#") => after_group(&body[1..]),
            Some("use") => body
                .iter()
                .position(|token| token == ";")
                .map_or(&[], |end| &body[end + 1..]),
            _ => return body,
        };
    }
}

fn is(token: Option<&String>, expected: &[&str]) -> bool {
    token.is_some_and(|token| expected.contains(&token.as_str()))
}

/// The module a `table!` call declares, `users` for `diesel::table! { public.users (id) { .. } }`.
pub(super) fn declared(call: &str) -> Option<String> {
    let (path, body) = call.split_once('!')?;
    if path.trim_end().rsplit(EXTERN).next()? != MACRO {
        return None;
    }
    let tokens = tokens(body);
    let named = after_preamble(tokens.get(1..)?);
    let named = if is(named.get(1), &["."]) { &named[2..] } else { named };
    named
        .first()
        .filter(|name| word(name) && is(named.get(1), &["(", "{"]))
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::declared;

    #[test]
    fn a_table_call_names_its_module() {
        let cases = [
            ("table! { users (id) { id -> Int8, } }", Some("users")),
            ("diesel::table! { users { id -> Int8, } }", Some("users")),
            ("::diesel::table!(public.users (id) { id -> Int8, });", Some("users")),
            ("diesel::table! { r#type (id) { id -> Int8, } }", Some("type")),
            (
                "table! { use diesel::sql_types::*; use super::Kind; /// The users.\n #[sql_name = \"user\"] users (id) { id -> Int8, } }",
                Some("users"),
            ),
            ("joinable!(posts -> users (user_id));", None),
            ("table!([\"a\", \"b\"]);", None),
            ("table!(rows);", None),
            ("table!();", None),
        ];
        for (call, expected) in cases {
            assert_eq!(declared(call).as_deref(), expected, "{call}");
        }
    }
}
