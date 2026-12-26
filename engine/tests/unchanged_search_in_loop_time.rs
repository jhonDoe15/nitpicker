//! Long chains and doubling paths that `unchanged-search-in-loop` has to get through quickly.
use std::fmt::Write as _;

#[allow(dead_code, reason = "each test target uses only some of these helpers")]
mod unchanged_search;

use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(10);
const SEARCH: &str = "function below(links: Map<string, string[]>, start: string) {
  const found = new Set([start]);
  for (const id of found) for (const next of links.get(id) ?? []) found.add(next);
  return found;
}\n";

/// How often the repeated search is reported.
fn found_in_time(case: &str, body: &str) -> usize {
    let started = Instant::now();
    let found = unchanged_search::findings(&[("chain.ts".to_string(), format!("{SEARCH}{body}"))]).len();
    assert!(started.elapsed() < LIMIT, "{case}: {:?}", started.elapsed());
    found
}

fn lines(count: usize, line: impl Fn(usize) -> String) -> String {
    (1..=count).map(line).collect()
}

fn in_a_loop(before: &str, start: &str) -> String {
    format!(
        "export function run(links: Map<string, string[]>, ids: string[], a0: string, z: any) {{\n{before}  \
         return ids.filter((id) => below(links, {start}).has(id));\n}}\n"
    )
}

#[test]
fn a_variable_that_is_set_again_under_many_tests() {
    let steps = lines(40, |i| format!("  if (z.b{i}) start = start + z.c{i};\n"));
    assert_eq!(
        found_in_time(
            "reassigned",
            &in_a_loop(&format!("  let start = a0;\n{steps}"), "start")
        ),
        1
    );
}

#[test]
fn a_graph_that_is_one_of_two_at_every_step() {
    let steps = lines(40, |i| {
        format!("  if (z.b{i}) graph = z.c{i} ? new Map(graph) : graph;\n")
    });
    let code = in_a_loop(&format!("  let graph = links;\n{steps}"), "a0").replace("below(links", "below(graph");
    assert_eq!(found_in_time("graphs", &code), 1);
}

#[test]
fn a_long_chain_of_functions_that_call_the_next_one() {
    let steps = lines(200, |i| {
        format!(
            "const f{i} = (m: Map<string, string[]>, s: string): Set<string> => f{}(m, s);\n",
            i - 1
        )
    });
    let code = in_a_loop("", "a0").replace("below(links", "f200(links");
    let start = "const f0 = below;\n";
    assert_eq!(found_in_time("calls", &format!("{start}{steps}{code}")), 1);
}

#[test]
fn functions_that_call_the_next_one_twice() {
    let steps = lines(200, |i| {
        let inner = i - 1;
        format!(
            "function f{i}(m: Map<string, string[]>, s: string): Set<string> {{\n  \
             return s ? f{inner}(m, s) : f{inner}(m, s);\n}}\n"
        )
    });
    let code = in_a_loop("", "a0").replace("below(links", "f200(links");
    assert_eq!(found_in_time("twice", &format!("const f0 = below;\n{steps}{code}")), 1);
}

#[test]
fn a_long_chain_of_objects_that_hold_the_one_before_twice() {
    let steps = lines(400, |i| {
        format!("  const a{i} = z.b ? {{ l: a{0}, r: a{0} }} : a{0};\n", i - 1)
    });
    let found = found_in_time("objects", &in_a_loop(&steps, "a400"));
    assert!(found <= 1);
}

#[test]
fn variables_that_are_all_set_from_each_other() {
    let names: Vec<String> = (0..12).map(|i| format!("v{i}")).collect();
    let mut before = format!("  let {};\n", names.join(", "));
    for name in &names {
        for other in names.iter().filter(|other| *other != name) {
            let _ = writeln!(before, "  {name} = {other} ?? a0;");
        }
    }
    assert_eq!(found_in_time("each-other", &in_a_loop(&before, "v0")), 1);
}

#[test]
fn many_loops_in_loops() {
    let head = lines(30, |i| format!("  for (const n{i} of z.l{i} as string[])\n"));
    let code = format!(
        "export function run(links: Map<string, string[]>, a0: string, z: any) {{\n  const kept: string[] = [];\n\
         {head}    if (below(links, a0).has(n30)) kept.push(n30);\n  return kept;\n}}\n"
    );
    assert_eq!(found_in_time("loops", &code), 1);
}

#[test]
fn a_class_with_many_methods_that_call_each_other() {
    let methods = lines(3000, |i| {
        let next = i % 3000 + 1;
        format!(
            "  private m{i}(id: string) {{ this.count = this.m{next}(id) + this.m{next}(id); return this.count; }}\n"
        )
    });
    let run = "  run(links: Map<string, string[]>, ids: string[], a: string) {
    return ids.filter((id) => this.m1(id) > 0 && below(links, a).has(id));
  }\n";
    assert_eq!(
        found_in_time(
            "methods",
            &format!("export class T {{\n  private count = 0;\n{methods}{run}}}\n")
        ),
        0
    );
}
