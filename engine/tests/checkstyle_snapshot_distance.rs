//! VariableDeclarationUsageDistance on a value read before the statements that change what it reads (#4256): a clock
//! read, or a reading of an object those statements call or pass on. Other far declarations are still reported.
use std::process::Command;

const SOURCE: &str = r#"package e;

class T {
  void clock() {
    long started = System.nanoTime();
    one();
    two();
    three();
    record(System.nanoTime() - started);
  }

  void sizes(Pool pool) {
    int before = pool.size();
    pool.remove("a");
    pool.clear();
    pool.add("b");
    check(before - 1, pool.size());
  }

  void fields() {
    int held = this.queue.size();
    drain(this.queue);
    one();
    two();
    check(held);
  }

  void passed(Source source) {
    String first = read(source);
    new Reader(source);
    one();
    two();
    check(first);
  }

  void far(Pool pool, Source other) {
    int untouched = pool.size();
    one();
    other.close();
    two();
    check(untouched);
    List<String> names = List.of("a");
    List.of("b");
    one();
    two();
    check(names);
    Object plain = new Object();
    one();
    two();
    three();
    check(plain);
    int after = pool.size();
    one();
    two();
    three();
    check(after);
    pool.clear();
  }

  void later(Pool pool) {
    Supplier<Integer> lazy = () -> pool.size();
    one();
    pool.clear();
    two();
    check(lazy);
    Supplier<Long> clock = () -> System.nanoTime();
    one();
    two();
    three();
    check(clock);
    int wrapped = read((pool));
    pool.clear();
    one();
    two();
    check(wrapped);
  }
}
"#;

#[test]
fn a_value_taken_before_the_statements_is_not_too_far() {
    let dir = std::env::temp_dir().join(format!("nitpicker-snapshot-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("e")).expect("dir");
    std::fs::write(dir.join("e/T.java"), SOURCE).expect("write");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "Checkstyle", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let text = std::fs::read_to_string(&out).expect("report");
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let found: Vec<&str> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| {
            finding["rule"]
                .as_str()
                .is_some_and(|rule| rule.contains("UsageDistance"))
        })
        .filter_map(|finding| {
            finding["message"]
                .as_str()
                .and_then(|message| message.split('\'').nth(1))
        })
        .collect();
    assert_eq!(found, ["untouched", "names", "plain", "after", "lazy", "clock"]);
}
