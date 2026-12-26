//! THROWS_METHOD_THROWS_CLAUSE_* on methods whose signature a contract fixes (#4198): not reported, unless
//! `--spotbugs-exact` asks for what SpotBugs says.
use std::process::Command;

const SOURCE: &str = "package e;

import org.aspectj.lang.ProceedingJoinPoint;
import org.aspectj.lang.annotation.Around;
import org.springframework.retry.annotation.Recover;

class Contracts extends UnknownLoader {
  @Override
  public String load(String key) throws Exception { return key; }

  @Around(\"@annotation(Timed)\")
  public Object time(ProceedingJoinPoint pjp) throws Throwable { return pjp.proceed(); }

  @Recover
  public String recover(RuntimeException failure) throws Exception { return \"\"; }

  @Around(\"@annotation(Timed)\")
  public Object skip(ProceedingJoinPoint pjp) throws Throwable { return null; }

  public Object plain(ProceedingJoinPoint pjp) throws Exception { return pjp; }

  public void own() throws Exception {}

  @Bean
  public Object chain(HttpSecurity http) throws Exception { return http.build(); }
}
";

const SECURITY: &str = "package e;

abstract class AbstractBuilder<O> {
  public final O build() throws Exception { return null; }
}

class HttpSecurity extends AbstractBuilder<Object> {}
";

fn lines(flags: &[&str]) -> Vec<u64> {
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-contract-throws-{}-{}",
        std::process::id(),
        flags.len()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("e")).expect("dir");
    std::fs::write(dir.join("e/Contracts.java"), SOURCE).expect("write");
    std::fs::write(dir.join("e/HttpSecurity.java"), SECURITY).expect("write");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--out"])
        .arg(&out)
        .args(flags)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut found: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| {
            finding["file"]
                .as_str()
                .is_some_and(|file| file.ends_with("Contracts.java"))
        })
        .filter(|finding| {
            finding["rule"]
                .as_str()
                .is_some_and(|rule| rule.starts_with("THROWS_METHOD_THROWS_CLAUSE"))
        })
        .filter_map(|finding| finding["line"].as_u64())
        .collect();
    found.sort_unstable();
    found
}

#[test]
fn contract_fixed_throws_clauses_are_left_out() {
    assert_eq!(lines(&[]), [18, 20, 22]);
    assert_eq!(lines(&["--spotbugs-exact"]), [9, 12, 15, 18, 20, 22]);
}
