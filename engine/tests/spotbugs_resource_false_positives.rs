//! False positives of the resource, stream and data-flow detectors (#4281, #4280, #4605, #4255, #4190, #4171, #4106,
//! #4166): each case pairs the shape that is not reported with a twin that still is.
use std::process::Command;

fn findings(source: &str, flags: &[&str]) -> Vec<(String, u64, u64)> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-resource-false-positives-{run}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(dir.join("T.java"), source).expect("write");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--format", "legacy", "--rules", "_SpotBugs", "--out"])
        .arg(&out)
        .args(flags)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let rule = finding["rule"].as_str().unwrap_or_default().to_string();
            (rule, finding["line"].as_u64().expect("line"), finding["priority"].as_u64().unwrap_or(0))
        })
        .collect()
}

/// The lines a rule is reported on, in order.
fn lines(rule: &str, source: &str, flags: &[&str]) -> Vec<u64> {
    let mut found: Vec<u64> = findings(source, flags).into_iter().filter(|(name, ..)| name == rule).map(|(_, line, _)| line).collect();
    found.sort_unstable();
    found
}

const DATABASE: &str = "package e;
import java.sql.*;
import javax.sql.DataSource;
class T {
  DataSource pool;
  void closedInFinally() throws SQLException {
    Connection conn = null;
    try {
      conn = pool.getConnection();
      conn.commit();
    } finally {
      closeQuietly(conn);
    }
  }
  static void closeQuietly(AutoCloseable c) { try { if (c != null) c.close(); } catch (Exception e) { } }
  Connection handedOut() throws SQLException {
    Connection c = pool.getConnection();
    c.setAutoCommit(false);
    return c;
  }
  void dropped() throws SQLException {
    Connection c = pool.getConnection();
    c.commit();
  }
}
";

#[test]
fn a_connection_closed_in_finally_or_returned_is_not_left_open() {
    assert_eq!(lines("ODR_OPEN_DATABASE_RESOURCE", DATABASE, &[]), [22]);
}
