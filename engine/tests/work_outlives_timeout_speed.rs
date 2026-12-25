//! `work-outlives-timeout` follows calls, values and callers. Long chains and paths that double at each step end fast.
mod work_outlives_timeout;

use std::fmt::Write;
use std::time::{Duration, Instant};
use work_outlives_timeout::findings;

const HEAD: &str = "=== only\n--- src/app.ts\nimport { withTimeout } from './timeout';\n";
const LIMIT: Duration = Duration::from_secs(1);

/// `count` numbered pieces of code, where `N` is the number and `M` the next one.
fn each(count: usize, piece: &str) -> String {
    let mut code = String::new();
    for number in 0..count {
        let next = (number + 1).to_string();
        writeln!(code, "{}", piece.replace('N', &number.to_string()).replace('M', &next)).expect("text");
    }
    code
}

/// The harms that are found, within the time limit.
fn harms(code: &str) -> Vec<String> {
    let started = Instant::now();
    let found = findings(&format!("{HEAD}{code}\n"), "only");
    let took = started.elapsed();
    assert!(took < LIMIT, "took {took:?}");
    found
        .iter()
        .map(|finding| finding["data"]["harm"].as_str().expect("harm").to_string())
        .collect()
}

const PAYS: &str = "import OpenAI from 'openai';
const openai = new OpenAI();
async function step(id: string) {
  for (const input of [id, 'b']) await openai.responses.create({ model: 'small', input });
}";

#[test]
fn paid_work_at_the_end_of_two_hundred_calls_is_found() {
    let calls = each(200, "const callN = (id: string) => callM(id);");
    let code = format!("{calls}{PAYS}\nconst call200 = step;\nexport const run = () => withTimeout(call0('a'), 100);");
    assert_eq!(harms(&code), ["goes-on-paying"]);
}

#[test]
fn functions_that_call_the_next_one_twice() {
    let calls = each(
        40,
        "async function callN(id: string) { await callM(id); await callM(id); }",
    );
    let code = format!("{calls}{PAYS}\nconst call40 = step;\nexport const run = () => withTimeout(call0('a'), 100);");
    assert_eq!(harms(&code), ["goes-on-paying"]);
}

#[test]
fn work_that_is_set_again_under_forty_tests() {
    let sets = each(40, "  if (id === 'N') work = step('M');");
    let code = format!(
        "{PAYS}\nexport async function run(id: string) {{\n  let work = step(id);\n{sets}  \
         await withTimeout(work, 100);\n}}"
    );
    assert!(harms(&code).is_empty());
}

#[test]
fn options_that_spread_the_ones_before_twice() {
    let options = each(40, "const optionsM = { ...optionsN, ...optionsN };");
    let code = format!(
        "import {{ Pool }} from 'pg';\nconst options0 = {{ max: 4 }};\n{options}const pool = new Pool(options40);
export const open = () => withTimeout(pool.connect(), 100);"
    );
    assert_eq!(harms(&code), ["never-given-back"]);
}

#[test]
fn timers_that_come_from_the_next_function_on_two_ways() {
    let timers = each(
        40,
        "function limitN(ms: number) { if (ms) return limitM(ms); return limitM(ms); }",
    );
    let code = format!(
        "{timers}const limit40 = (ms: number) => new Promise((_, reject) => setTimeout(reject, ms));
{PAYS}\nexport const run = () => Promise.race([step('a'), limit0(100)]);"
    );
    assert_eq!(harms(&code), ["goes-on-paying"]);
}

#[test]
fn callers_that_each_have_many_callers() {
    let level = |number: usize| {
        let calls = (0..20).map(|_| format!("await up{number}();")).collect::<String>();
        (0..4)
            .map(|_| format!("async () => {{ {calls} }}, "))
            .collect::<String>()
    };
    let levels: String = (0..5)
        .map(|number| {
            format!(
                "const list{number} = [{}];\nasync function up{}() {{ await up{number}(); await up{number}(); }}\n",
                level(number),
                number + 1
            )
        })
        .collect();
    let code = format!("{PAYS}\nasync function up0() {{ await withTimeout(step('a'), 100); }}\n{levels}");
    assert_eq!(harms(&code), ["goes-on-paying"]);
}

#[test]
fn functions_that_call_each_other_in_a_circle() {
    let code = "async function first(id: string) { await second(id); }
import OpenAI from 'openai';
const openai = new OpenAI();
async function second(id: string) {
  await first(id);
  for (const input of [id, 'b']) await openai.responses.create({ model: 'small', input });
}
const wait = (ms: number): any => wait(ms);
export const run = () => Promise.race([first('a'), wait(100)]);
export const go = () => withTimeout(first('a'), 100);";
    assert_eq!(harms(code), ["goes-on-paying"]);
}
