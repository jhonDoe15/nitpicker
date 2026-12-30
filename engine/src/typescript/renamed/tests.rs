//! Expected texts are what the JavaScript normalizer over the TypeScript compiler wrote for the same source.
use super::normalized;
use crate::typescript::{tree::Tree, with_parsed};

fn blanked(path: &str, text: &str, drops_rows: bool) -> String {
    with_parsed(path, text, |file| {
        assert!(!file.panicked, "{path} does not parse: {:?}", file.errors);
        normalized(text, &Tree::of(file.program), drops_rows)
    })
}

#[test]
fn names_values_and_type_declarations_are_blanked_on_their_own_lines() {
    let source = include_str!("cases/source/names.ts.txt");
    let found = blanked("names.ts", source, false);
    assert_eq!(found, include_str!("cases/blanked/names.ts.txt"));
    assert_eq!(found.lines().count(), source.lines().count());
}

#[test]
fn markup_is_blanked_and_the_code_in_it_stays() {
    let found = blanked("markup.tsx", include_str!("cases/source/markup.tsx.txt"), false);
    assert_eq!(found, include_str!("cases/blanked/markup.tsx.txt"));
}

#[test]
fn plain_javascript_is_read_too() {
    let found = blanked("plain.js", include_str!("cases/source/plain.js.txt"), false);
    assert_eq!(found, include_str!("cases/blanked/plain.js.txt"));
}

#[test]
fn only_dropping_rows_reads_the_calls_and_templates_of_a_table_as_data() {
    let source = include_str!("cases/source/rows.ts.txt");
    assert_eq!(
        blanked("rows.ts", source, false),
        include_str!("cases/blanked/rows.ts.txt")
    );
    assert_eq!(
        blanked("rows.ts", source, true),
        include_str!("cases/without-rows/rows.ts.txt")
    );
}
