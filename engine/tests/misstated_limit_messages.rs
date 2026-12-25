//! What a finding of `misstated-limit` says, and that strange input does not slow it down.
mod marked_cases;

use std::fmt::Write;
use std::time::{Duration, Instant};

const COMMAND: &str = "misstated-limit";
const ADVICE: &str = "Make both name the same limit, or build the text from one constant.";

fn said(group: &str, code: &str) -> String {
    marked_cases::message(COMMAND, group, "src/check.ts", &format!("{code}\n"))
}

#[test]
fn it_names_the_smallest_value_and_quotes_the_text() {
    let message = said("smallest", "export const name = z.string().min(6, 'Must be at least 8 characters');");
    let expected = "`6` is the smallest value this check accepts, but its text says `at least 8`.";
    assert_eq!(message, format!("{expected} {ADVICE}"));
}

#[test]
fn it_names_the_largest_value_and_quotes_the_text() {
    let message = said("largest", "export const name = z.string().max(200, 'Use 255 characters or less');");
    let expected = "`200` is the largest value this check accepts, but its text says `255 characters or less`.";
    assert_eq!(message, format!("{expected} {ADVICE}"));
}

#[test]
fn a_strict_comparison_names_the_value_it_accepts() {
    let code = "export function check(name: string) {\n  \
                if (name.length <= 6) throw new Error('Use at least 9 letters');\n}";
    let expected = "`6` makes 7 the smallest value this check accepts, but its text says `at least 9`.";
    assert_eq!(said("strict", code), format!("{expected} {ADVICE}"));
}

#[test]
fn a_constant_is_shown_with_its_value() {
    let code = "const LONGEST = 5 * 100;\nexport const name = z.string().max(LONGEST, 'At most 200 characters');";
    let expected = "`LONGEST` (500) is the largest value this check accepts, but its text says `At most 200`.";
    assert_eq!(said("constant", code), format!("{expected} {ADVICE}"));
}

#[test]
fn a_range_is_quoted_from_its_first_to_its_last_number() {
    let code = "export function check(hour: number) {\n  \
                if (hour < 0 || hour > 23) throw new Error('hour must be between 1 and 23');\n}";
    let expected = "`0` is the smallest value this check accepts, but its text says `1 and 23`.";
    assert_eq!(said("range", code), format!("{expected} {ADVICE}"));
}

fn many(lines: usize, line: impl Fn(usize) -> String) -> String {
    (0..lines).fold(String::new(), |mut text, index| {
        writeln!(text, "{}", line(index)).expect("text");
        text
    })
}

/// The time for a file that holds `code` and, at its end, one place to report.
fn time_of(group: &str, code: &str) -> Duration {
    let start = Instant::now();
    said(group, &format!("{code}\nexport const name = z.string().min(6, 'at least 8 characters');"));
    start.elapsed()
}

#[test]
fn constants_that_double_the_ways_to_a_value_are_read_once() {
    let constants = many(60, |index| format!("const N{} = N{index} + N{index};", index + 1));
    let rounds = "const A = B;\nconst B = A;\nexport const size = z.min(A, 'at least 3');";
    let code = format!("const N0 = 1;\n{constants}export const top = z.min(N60, 'Pick another one');\n{rounds}");
    assert!(time_of("constants", &code) < Duration::from_secs(1));
}

#[test]
fn a_long_condition_and_a_long_text_are_read_in_one_go() {
    let terms = (0..400).map(|index| format!("sizes[{index}] < {index}")).collect::<Vec<_>>().join(" || ");
    let words = "at least or more than ".repeat(4000);
    let code = format!(
        "export function check(sizes: number[]) {{\n  if ({terms}) throw new Error('too small');\n  \
         if (sizes[0] < 3) throw new Error('{words}');\n}}"
    );
    assert!(time_of("long", &code) < Duration::from_secs(1));
}

#[test]
fn choices_inside_choices_are_read_once() {
    let choices = many(150, |index| format!("size > {} ? 'at most {}' :", 1000 - index, 1000 - index));
    let code = format!("export const problem = (size: number) =>\n{choices}  undefined;");
    assert!(time_of("choices", &code) < Duration::from_secs(1));
}
