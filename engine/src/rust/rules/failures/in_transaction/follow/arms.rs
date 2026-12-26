use super::super::scope::File;
use super::Value;
use crate::rust::rules::support::View;

const DATABASE_ERRORS: &[&str] = &[
    "database", "db", "sqlx", "sql", "postgres", "diesel", "seaorm", "query", "exec",
];
const DATABASE_WORDS: &[&str] = &[
    "unique",
    "duplicate",
    "constraint",
    "violation",
    "conflict",
    "clash",
    "code",
    "sqlstate",
    "as_database_error",
    "sqlerr",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Failed,
    Worked,
    Either,
    OtherFailure,
}

impl Side {
    pub fn can_fail(self) -> bool {
        matches!(self, Side::Failed | Side::Either)
    }

    pub fn can_work(self) -> bool {
        matches!(self, Side::Worked | Side::Either)
    }
}

pub fn asks_about_the_database(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let mut words = lower.split(|letter: char| !letter.is_ascii_alphanumeric());
    words.any(|word| {
        DATABASE_WORDS
            .iter()
            .any(|known| word.starts_with(known) && (*known != "code" || word == "code"))
    }) || lower.contains("as_database_error")
}

fn names_the_database(path: &str) -> bool {
    let last = path.rsplit("::").next().unwrap_or(path).to_ascii_lowercase();
    let bare = last
        .trim_end_matches("error")
        .trim_end_matches("failed")
        .trim_end_matches("err");
    DATABASE_ERRORS.contains(&bare)
}

fn constructor<'v>(view: &View<'v>, pattern: u32) -> &'v str {
    view.field(pattern, "type")
        .map_or(view.text(pattern), |path| view.text(path))
}

fn failure_side(view: &View, pattern: u32) -> Side {
    let mut children = view.children(pattern).iter().copied();
    children
        .find(|child| view.nodes[*child as usize].field.is_none())
        .map_or(Side::Failed, |inner| failure(view, inner))
}

fn failure(view: &View, inner: u32) -> Side {
    if view.kind(inner) == "captured_pattern" {
        let narrowed = view.children(inner).iter().skip(1).last();
        return narrowed.map_or(Side::Failed, |narrowed| failure(view, *narrowed));
    }
    let is_binding = matches!(
        view.kind(inner),
        "identifier" | "ref_pattern" | "mut_pattern" | "reference_pattern"
    );
    let is_name = !constructor(view, inner).starts_with(|first: char| first.is_ascii_uppercase());
    if is_binding && is_name {
        return Side::Failed;
    }
    if view.kind(inner) == "or_pattern" {
        let any = view
            .children(inner)
            .iter()
            .any(|one| names_the_database(constructor(view, *one)));
        return if any { Side::Failed } else { Side::OtherFailure };
    }
    if names_the_database(constructor(view, inner)) {
        Side::Failed
    } else {
        Side::OtherFailure
    }
}

pub fn side_of(view: &View, pattern: u32, value: Value) -> Side {
    if view.kind(pattern) == "captured_pattern" {
        let narrowed = view.children(pattern).iter().skip(1).last();
        return narrowed.map_or(Side::Either, |narrowed| side_of(view, *narrowed, value));
    }
    if view.kind(pattern) == "or_pattern" {
        let sides: Vec<Side> = view
            .children(pattern)
            .iter()
            .map(|one| side_of(view, *one, value))
            .collect();
        let has = |side: Side| sides.contains(&side);
        return match (has(Side::Failed), has(Side::Worked)) {
            (true, true) => Side::Either,
            (true, false) => Side::Failed,
            (false, true) => Side::Worked,
            (false, false) if has(Side::Either) => Side::Either,
            _ => Side::OtherFailure,
        };
    }
    let name = constructor(view, pattern);
    let last = name.rsplit("::").next().unwrap_or(name);
    match (value, last) {
        (Value::Result, "Ok") => Side::Worked,
        (Value::Result, "Err") => failure_side(view, pattern),
        (Value::Option { failed_is_none }, "Some") => {
            if failed_is_none {
                Side::Worked
            } else {
                Side::Failed
            }
        }
        (Value::Option { failed_is_none }, "None") => {
            if failed_is_none {
                Side::Failed
            } else {
                Side::Worked
            }
        }
        (Value::Truth { good }, "true") => {
            if good {
                Side::Worked
            } else {
                Side::Failed
            }
        }
        (Value::Truth { good }, "false") => {
            if good {
                Side::Failed
            } else {
                Side::Worked
            }
        }
        _ => Side::Either,
    }
}

fn name_of(view: &View, pattern: u32) -> Option<u32> {
    let name = match view.kind(pattern) {
        "captured_pattern" => view.children(pattern).first().copied()?,
        "identifier" => pattern,
        _ => return None,
    };
    view.text(name)
        .starts_with(|first: char| first.is_ascii_lowercase())
        .then_some(name)
}

pub struct Arm {
    pub side: Side,
    pub value: Option<u32>,
    pub name: Option<u32>,
}

pub fn arms(file: &File, matched: u32, value: Value) -> Vec<Arm> {
    let view = &file.view;
    let Some(body) = view.field(matched, "body") else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut is_failure_taken = false;
    for arm in view.children(body).iter().filter(|arm| view.kind(**arm) == "match_arm") {
        let Some(pattern) = view.field(*arm, "pattern") else {
            continue;
        };
        let guard = view.field(pattern, "condition");
        let inner = view
            .children(pattern)
            .iter()
            .copied()
            .find(|child| Some(*child) != guard);
        let mut side = inner.map_or(Side::Either, |inner| side_of(view, inner, value));
        let fails = side.can_fail();
        if fails && guard.is_some_and(|guard| !asks_about_the_database(view.text(guard))) {
            side = if side == Side::Either {
                Side::Worked
            } else {
                Side::OtherFailure
            };
        } else if fails && is_failure_taken {
            side = Side::Worked;
        }
        is_failure_taken |= fails && guard.is_none();
        let name = inner
            .filter(|_| side != Side::Worked)
            .and_then(|inner| name_of(view, inner));
        found.push(Arm {
            side,
            value: view.field(*arm, "value"),
            name,
        });
    }
    found
}
