use serde_json::Value;
use std::fmt::Write as _;

const STATS: &str = "
pub mod a;
#[derive(Default)]
pub struct Stats { total: u64 }
#[derive(Clone, Copy)]
pub struct Mark(u64);

impl Clone for Dot { fn clone(&self) -> Self { *self } }
pub struct Dot(u64);
impl Dot { pub fn one(self) {} pub fn two(self) {} pub fn three(self) {} }
impl Mark { pub fn one(self) {} pub fn two(self) {} pub fn three(self) {} }
impl Stats {
    pub fn add(&mut self, n: u64) { self.total += n; }
    pub fn mark(&mut self) -> Result<(), String> { Ok(()) }
    pub fn close(self) -> u64 { self.total }
    pub fn read(&self) -> u64 { self.total }
    pub fn with(&mut self, n: u64) -> &mut Self { self.total += n; self }
}
pub struct Held { pub stats: Stats, pub count: u64 }
";

fn runs(name: &str, body: &str) -> Vec<String> {
    let text = format!(
        "use crate::*;\nimpl Copy for Dot {{}}\npub fn act(mut stats: Stats, held: &mut Held, on: bool) \
          -> Result<u64, String> {{\n{body}\n}}\n"
    );
    let report = super::report(name, &[("src/lib.rs", STATS), ("src/a.rs", &text)]);
    let callables = report["design"]["callables"].as_array().expect("callables").clone();
    let named = |id: &Value| {
        let target = callables.iter().find(|callable| callable["id"] == *id).expect("target");
        assert_eq!(target["owner"], "shop::Stats");
        target["name"].as_str().expect("name").to_string()
    };
    let mut found: Vec<(String, String)> = Vec::new();
    for call in callables
        .iter()
        .filter_map(|callable| callable["calls"].as_array())
        .flatten()
    {
        let run = format!(
            "{} {}",
            call["receiver"].as_str().expect("receiver"),
            call["run"].as_str().expect("run")
        );
        match found.iter_mut().find(|(known, _)| *known == run) {
            Some((_, steps)) => {
                let _ = write!(steps, " {}", named(&call["target"]));
            }
            None => found.push((run, named(&call["target"]))),
        }
    }
    let shown = |(run, steps): (String, String)| format!("{}: {steps}", run.split(' ').next().expect("receiver"));
    found.into_iter().map(shown).collect()
}

fn each(name: &str, bodies: &[&str], expected: &[&str]) {
    for (at, body) in bodies.iter().enumerate() {
        assert_eq!(runs(&format!("{name}-{at}"), body), expected, "{body}");
    }
}

#[test]
fn statements_that_change_one_value_in_a_row_are_its_steps() {
    let bodies = [
        "stats.add(1); stats.mark().unwrap(); let n = stats.close(); Ok(n)",
        "stats.add(1); log(); stats.mark()?; Ok({ let n = 1; n + stats.close() })",
        "if on { stats.add(1); stats.mark()?; let n = stats.close(); return Ok(n); } Ok(0)",
        "loop { stats.add(1); stats.mark()?; return stats.close(); }",
    ];
    let read_on = ["stats.add(1); stats.mark()?; let n = stats.close().checked_add(1).ok_or(String::new())?; Ok(n)"];
    each("read-on", &read_on, &["stats: add mark close"]);
    let optional = ["stats.add(1); if on { stats.mark()?; } stats.add(2); let n = stats.close(); Ok(n)"];
    each("optional", &optional, &["stats: add add close"]);
    let plain = [
        "stats.add(1); if on { /* why */ stats.mark()?; } stats.add(2); let n = stats.close(); Ok(n)",
        "stats.add(1); if on { stats.with(1); stats.add(9) } stats.add(2); let n = stats.close(); Ok(n)",
        "stats.add(1); println!(\"{on:?} stats\"); stats.add(2); let n = stats.close(); Ok(n)",
    ];
    each("plain", &[plain[0], plain[2]], &["stats: add add close"]);
    each("builder-inside", &[plain[1]], &[]);
    let no_semicolon = ["stats.add(1); if on { stats.add(9) } stats.add(2); let n = stats.close(); Ok(n)"];
    each("no-semicolon", &no_semicolon, &["stats: add add close"]);
    each(
        "split",
        &["held\n.stats.add(1); held.stats.add(2); held.stats.add(3); Ok(0)"],
        &["held.stats: add add add"],
    );
    each("steps", &[bodies[0], bodies[2], bodies[3]], &["stats: add mark close"]);
    each("read-within", &[bodies[1]], &[]);
    let count = "held.count = 1; if held.count > 1 { held.stats.mark(); }";
    let beside = format!("held.stats.add(1); {count} held.stats.add(2); held.stats.mark()");
    each("beside", &[&beside], &["held.stats: add add mark"]);
    let nested = ["held.stats.add(1); held.stats.add(on.into()); held.stats.mark()"];
    each("field", &nested, &["held.stats: add add mark"]);
}

#[test]
fn a_read_a_way_out_or_another_block_ends_the_steps() {
    let bodies = [
        "stats.add(1); let n = stats.read(); stats.mark()?; Ok(stats.close() + n)",
        "stats.add(1); let n = stats.mark(); let m = stats.close(); n.map(|_| m)",
        "stats.add(1); if on { return Ok(1); } stats.mark()?; let n = stats.close(); Ok(n)",
        "stats.add(1); other()?; stats.mark()?; let n = stats.close(); Ok(n)",
        "stats.add(1); if on { log(); stats.mark()?; } stats.add(2); let n = stats.close(); Ok(n)",
        "stats.add(1); if on { stats.mark()?; } else { log(); } stats.add(2); let n = stats.close(); Ok(n)",
        "stats.add(1); if stats.read() > 1 { stats.mark()?; } stats.add(2); let n = stats.close(); Ok(n)",
        "stats.add(1); if on { stats.mark()?; } let n = stats.close(); Ok(n)",
        "stats.add(1); println!(\"{}\", stats.read()); stats.mark()?; let n = stats.close(); Ok(n)",
        "stats.add(1); println!(\"{stats:?}\"); stats.mark()?; let n = stats.close(); Ok(n)",
        "stats.add(1); println!(\"{}\", other()?); stats.mark()?; let n = stats.close(); Ok(n)",
        "stats.add(1); ensure!(on); stats.mark()?; let n = stats.close(); Ok(n)",
        "let dot = Dot(1); dot.one(); dot.two(); dot.three(); Ok(0)",
        "held.stats.add(1); held.reset(); held.stats.add(2); held.stats.mark()",
        "held.stats.add(1); send(held); held.stats.add(2); held.stats.mark()",
        "held.stats.add(1); held.stats.total = 0; held.stats.add(2); held.stats.mark()",
        "stats.with(1).with(2); stats.with(3); stats.with(4); Ok(0)",
        "stats.read(); stats.read(); stats.read(); Ok(0)",
        "let mark = Mark(1); mark.one(); mark.two(); mark.three(); Ok(0)",
        "let mut stats = pick(); stats.add(1); stats.mark()?; let n = stats.close(); Ok(n)",
    ];
    each("ends", &bodies, &[]);
}
