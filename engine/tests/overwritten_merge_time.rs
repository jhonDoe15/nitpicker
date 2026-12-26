//! Long chains of variables that `overwritten-merge` has to get through quickly.
use std::fmt::Write as _;

#[allow(dead_code, reason = "each test target uses only some of these helpers")]
mod project_check;

use std::time::{Duration, Instant};

const COMMAND: &str = "overwritten-merge";

const LIMIT: Duration = Duration::from_secs(30);

fn answers_in_time(case: &str, body: &str) {
    let text = format!("export function f(o: any, z: any) {{\n{body}return {{ headers: last, ...o }};\n}}\n");
    let started = Instant::now();
    project_check::answered(COMMAND, case, &[("src/a.ts".to_string(), text)]);
    assert!(started.elapsed() < LIMIT, "{case}: {:?}", started.elapsed());
}

fn doubled(step: impl Fn(usize) -> String) -> String {
    let steps: String = (1..=2000).map(step).collect();
    format!("const a0 = {{ ...o.headers }};\n{steps}const last = a2000;\n")
}

#[test]
fn a_long_chain_of_objects_that_spread_the_one_before_twice() {
    answers_in_time(
        "spread-twice",
        &doubled(|i| format!("const a{i} = {{ ...a{0}, ...a{0} }};\n", i - 1)),
    );
}

#[test]
fn a_long_chain_of_choices_between_the_one_before_and_a_list_of_it() {
    answers_in_time(
        "choices",
        &doubled(|i| format!("const a{i} = z.b ? a{0} : [a{0}];\n", i - 1)),
    );
}

#[test]
fn variables_that_are_all_set_from_each_other() {
    let names: Vec<String> = (0..12).map(|i| format!("v{i}")).collect();
    let mut body = format!("let {};\n", names.join(", "));
    for name in &names {
        names.iter().filter(|other| *other != name).for_each(|other| {
            let _ = writeln!(body, "{name} = {other} || 1;");
        });
    }
    answers_in_time("each-other", &(body + "const last = v0;\n"));
}
