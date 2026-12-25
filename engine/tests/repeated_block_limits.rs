mod repeated_block;

use repeated_block::{Files, blocks, class, findings, projects, script};
use std::fmt::Write;
use std::time::{Duration, Instant};

const SCRIPTS: [&str; 3] = ["orders", "people", "rooms"];
const CLASSES: [&str; 3] = ["Orders", "People", "Rooms"];
const LIMIT: Duration = Duration::from_secs(10);

#[test]
fn script_blocks_below_the_clone_check_are_reported() {
    blocks(
        include_str!("repeated_block_limits/script-reported.txt"),
        script,
        SCRIPTS,
    );
}

#[test]
fn script_blocks_of_the_clone_check_or_that_only_pass_on_stay_silent() {
    blocks(include_str!("repeated_block_limits/script-silent.txt"), script, SCRIPTS);
}

#[test]
fn java_blocks_below_the_clone_check_are_reported() {
    blocks(include_str!("repeated_block_limits/java-reported.txt"), class, CLASSES);
}

#[test]
fn java_blocks_of_the_clone_check_stay_silent() {
    blocks(include_str!("repeated_block_limits/java-silent.txt"), class, CLASSES);
}

#[test]
fn script_projects_leave_elements_and_hook_logic_alone() {
    projects(include_str!("repeated_block_limits/script-projects.txt"));
}

#[test]
fn java_projects_compare_fields_and_types_of_the_file() {
    projects(include_str!("repeated_block_limits/java-projects.txt"));
}

fn in_a_short_time(files: Files, expected: usize) {
    let start = Instant::now();
    assert_eq!(findings(&files).len(), expected);
    assert!(start.elapsed() < LIMIT, "{:?}", start.elapsed());
}

fn nested(times: usize, open: &str, inner: &str, close: &str) -> String {
    format!("{}{inner}{}", open.repeat(times), close.repeat(times))
}

#[test]
fn sixty_callbacks_inside_each_other_are_read_in_a_short_time() {
    let block = format!(
        "  {};",
        nested(60, "store.watch(page, (row) => { ", "store.keep(row);", " })")
    );
    in_a_short_time(SCRIPTS.iter().map(|name| script(name, &block)).collect(), 0);
}

#[test]
fn forty_conditions_inside_each_other_are_read_in_a_short_time() {
    let way = "if (request.open()) { request.next(); } else { ";
    let block = format!("    {}", nested(40, way, "store.keep(rows.size() + 1);", " }"));
    in_a_short_time(CLASSES.iter().map(|name| class(name, &block)).collect(), 0);
}

#[test]
fn a_line_written_six_thousand_times_is_compared_in_a_short_time() {
    let line = "const results = data ?? { rows: [], perPage: 10, page: 1, pages: Math.max(page, 1) };";
    let file = |number: usize| {
        let mut text = String::new();
        for place in 0..20 {
            let own = number * 20 + place;
            let head = format!("export function show{own}(data, page, store) {{\n  store.open{own}();");
            writeln!(text, "{head}\n  {line}\n  store.keep{own}(results);\n}}").expect("a written function");
        }
        (format!("src/show{number}.ts"), text)
    };
    in_a_short_time((0..300).map(file).collect(), 300);
}

#[test]
fn two_thousand_statements_in_one_script_function_are_read_in_a_short_time() {
    let step = |at: usize| {
        format!("if (a{at} > b) {{ c.push(a{at} * 2, b[{at}]); }} else {{ d.set(a{at}, b ? c : e.f({at})); }}")
    };
    let file = |name: &&str| {
        let lines: Vec<String> = (0..2000)
            .map(|at| format!("  {}\n  e.{name}{at}();\n", step(at)))
            .collect();
        (
            format!("src/{name}.ts"),
            format!("export function {name}(b, c, d, e) {{\n{}}}\n", lines.concat()),
        )
    };
    in_a_short_time(SCRIPTS.iter().map(file).collect(), 6000);
}

#[test]
fn two_thousand_statements_in_one_java_method_are_read_in_a_short_time() {
    let step =
        |at: usize| format!("if (b > {at}) {{ c.add(b * {at} + d); }} else {{ c.remove(d + {at} * 3); c.add(d); }}");
    let file = |name: &&str| {
        let lines: Vec<String> = (0..2000)
            .map(|at| format!("    {}\n    d = {name}.at{at}();\n", step(at)))
            .collect();
        let method = format!(
            "  void read(int b, java.util.List<Integer> c, int d) {{\n{}  }}",
            lines.concat()
        );
        (
            format!("src/{name}.java"),
            format!("package shop;\n\nclass {name} {{\n{method}\n}}\n"),
        )
    };
    in_a_short_time(CLASSES.iter().map(file).collect(), 6000);
}

#[test]
fn one_statement_written_two_thousand_times_in_a_function_is_compared_in_a_short_time() {
    let block = "  if (data.open && data.size > 3) { store.push(data.a * 2, page[1], data.c, data.e); }\n".repeat(2000);
    in_a_short_time(SCRIPTS.iter().map(|name| script(name, block.trim_end())).collect(), 0);
}

#[test]
fn eight_thousand_statements_on_one_line_are_read_in_a_short_time() {
    let step = |at: usize| format!("if(a{at}>b){{c.push(a{at}*2,b[{at}]);}}else{{d.set(a{at},b?c:e.f({at}));}}");
    let line: String = (0..8000).map(step).collect();
    let file = |name: &&str| {
        (
            format!("src/{name}.js"),
            format!("function {name}(b,c,d,e){{{line}}}\n"),
        )
    };
    in_a_short_time(SCRIPTS.iter().map(file).collect(), 0);
}
