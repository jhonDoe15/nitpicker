//! CheckReturnValue on `executor.submit(this::count)`: javac picks `submit(Callable<T>)` for a method reference that
//! returns a value, so the reference's result is used and only FutureReturnValueIgnored applies.
use std::process::Command;

fn check_return_value_lines(source: &str) -> Vec<u64> {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-submit-reference-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    std::fs::write(dir.join("Jobs.java"), source).expect("source");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut lines: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "CheckReturnValue")
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    lines.sort_unstable();
    lines
}

const SOURCE: &str = "package p;
import java.util.concurrent.ExecutorService;
import com.google.errorprone.annotations.CheckReturnValue;

public final class Jobs {
  private final ExecutorService executor;
  Jobs(ExecutorService executor) { this.executor = executor; }
  public void start() {
    executor.submit(this::count);
    executor.submit(this::mustUse);
    Runnable direct = this::mustUse;
  }
  public int count() {
    return 1;
  }
  @CheckReturnValue
  public int mustUse() {
    return 1;
  }
}
";

#[test]
fn submit_takes_a_value_returning_reference_as_a_callable() {
    assert_eq!(check_return_value_lines(SOURCE), vec![11]);
}
