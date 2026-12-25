//! javac counts an empty statement (`;`) as a statement of its own. A lambda body `{ call(); ; }` therefore holds two
//! statements, so AssertThrowsMinimizer does not take it as the one call under test, and a catch block that holds only
//! `;` is not empty for TryFailRefactoring. The shapes below are the javac reading of those blocks, not Error Prone rows.
use std::path::{Path, PathBuf};
use std::process::Command;

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("dir");
    for entry in std::fs::read_dir(from).expect("read") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copy");
        }
    }
}

fn reports(check: &str, source: &str) -> Vec<(u64, String)> {
    let root: PathBuf = std::env::temp_dir().join(format!(
        "nitpicker-engine-empty-statement-{}-{check}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    copy(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/errorprone/org/junit"),
        &root.join("org/junit"),
    );
    std::fs::create_dir_all(root.join("e")).expect("dir");
    std::fs::write(root.join("e/T.java"), source).expect("write");
    let out = root.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "_ErrorProne", "--test-only", "--out"])
        .arg(&out)
        .arg("--errorprone-only")
        .arg(check)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&root);
    let mut rows: Vec<(u64, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == check)
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

const MINIMIZER: &str = "package e;

import static org.junit.Assert.assertThrows;

import org.junit.Test;

public class T {
  static class Builder {
    Builder setBar(Object bar) { return this; }
  }
  static Builder builder() { return new Builder(); }
  static Object make() { return new Object(); }

  @Test
  public void single() {
    Builder b = builder();
    assertThrows(IllegalStateException.class, () -> { b.setBar(make()); });
  }

  @Test
  public void withEmptyStatement() {
    Builder b = builder();
    assertThrows(IllegalStateException.class, () -> { b.setBar(make()); ; });
  }
}
";

#[test]
fn a_lambda_block_with_an_empty_statement_is_not_the_one_call_under_test() {
    let lines: Vec<u64> = reports("AssertThrowsMinimizer", MINIMIZER)
        .into_iter()
        .map(|row| row.0)
        .collect();
    assert_eq!(lines, vec![17]);
}

const TRY_FAIL: &str = "package e;

import static org.junit.Assert.fail;

import org.junit.Test;

public class T {
  static void work() throws java.io.IOException {}

  @Test
  public void emptyCatch() throws Exception {
    try {
      work();
      fail();
    } catch (java.io.IOException expected) {
    }
  }

  @Test
  public void catchWithEmptyStatement() throws Exception {
    try {
      work();
      fail();
    } catch (java.io.IOException expected) {
      ;
    }
  }
}
";

#[test]
fn a_catch_block_holding_only_an_empty_statement_binds_the_thrown_exception() {
    let rows = reports("TryFailRefactoring", TRY_FAIL);
    assert_eq!(rows.iter().map(|row| row.0).collect::<Vec<_>>(), vec![12, 21]);
    assert!(!rows[0].1.contains("var expected"), "{}", rows[0].1);
    assert!(rows[1].1.contains("var expected = assertThrows"), "{}", rows[1].1);
}
