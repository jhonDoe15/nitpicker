use serde_json::Value;
use std::process::Command;

const SOURCE: &str = "\
function written(text: string): { written: boolean; error?: unknown } { return { written: !!text }; }
function counted(items: string[]) { return items.length; }
const listed = (items: string[]) => [...items];
function awaited(): Promise<string> { return fetch('x').then(String); }
function forwarded(items: string[]) { return items.sort(); }
function nothing(items: string[]): void { items.pop(); }
function fluent(this: Builder): Builder { return this; }
function generic<T>(run: () => T): T { return run(); }
function asserted(value: unknown): asserts value is string {}
function handed(items: string[]) { items.pop(); return items; }
const sleep = (ms: number) => new Promise((done) => setTimeout(done, ms));
type Done = Promise<void>;
function flush(): Done { return Promise.resolve(); }
function like(): PromiseLike<void> { return Promise.resolve(); }
function acquire() { return { close() {} }; }
const cast = ((x: number) => x + 1) satisfies (x: number) => number;
const removed = (items: Record<string, number>) => delete items.a;
function chain() { return { then: () => 1 }; }
function held() { const pending = write(); return pending; }
export function kept() { return 1; }
function valued() { return 1; }
function read() { return 1; }
function lazy() { return undefined; }
const typed: () => number = () => 1;
function* steps() { return 1; }
function stop() {}
function subscribed(): () => void { return register(); }
async function connected(): Promise<(() => void) | undefined> { return register(); }
function named() { return stop; }
function chosen(items: string[]) { const off = () => items.pop(); return items.length ? off : stop; }
function mixed(items: string[]) { return items.length ? stop : 'none'; }
function reassigned() { let off: unknown = () => 1; off = 2; return off; }
function either(): string | (() => void) { return register(); }
export async function main(items: string[]) {
  written('a');
  written('b');
  counted(items);
  listed(items);
  awaited();
  forwarded(items);
  nothing(items);
  fluent();
  generic(() => 1);
  asserted(items);
  handed(items);
  sleep(1);
  flush();
  like();
  using lock = acquire();
  cast(1);
  removed({});
  chain();
  await held();
  kept();
  [1].map(valued);
  valued();
  const total = read() + 1;
  lazy();
  typed();
  steps();
  subscribed();
  await connected();
  named();
  chosen(items);
  mixed(items);
  reassigned();
  either();
  return total;
}
";

#[test]
fn lists_the_results_that_every_caller_drops() {
    let work = std::env::temp_dir().join(format!("nitpicker-engine-unused-results-{}", std::process::id()));
    std::fs::create_dir_all(work.join("src")).expect("folder");
    std::fs::write(work.join("src/a.ts"), SOURCE).expect("source");
    std::fs::write(work.join("files.txt"), "src/a.ts").expect("list");
    let out = work.join("calls.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["call-sites", "--out"])
        .arg(&out)
        .arg("--project")
        .arg(&work)
        .arg("--files")
        .arg(work.join("files.txt"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let facts: Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("output")).expect("json");
    std::fs::remove_dir_all(&work).expect("clean up");
    let listed = facts["unusedResults"].as_array().expect("unused results");
    let found: Vec<(&str, &str)> = listed
        .iter()
        .map(|one| {
            (
                one["name"].as_str().unwrap_or(""),
                one["failure"].as_str().unwrap_or(""),
            )
        })
        .collect();
    assert_eq!(
        found,
        vec![
            ("written", "error"),
            ("counted", ""),
            ("listed", ""),
            ("awaited", ""),
            ("kept", ""),
            ("mixed", ""),
            ("reassigned", ""),
            ("either", ""),
        ]
    );
}
