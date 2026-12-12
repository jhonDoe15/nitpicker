//! Error Prone checks hardened against the false positives of #3900: each case pairs the shape that is no longer
//! reported with a twin that still is. These depart from Error Prone on purpose (see the known differences in
//! docs/java-preset/error-prone-and-nullaway.md).
use std::path::PathBuf;
use std::process::Command;

fn lines(check: &str, files: &[(&str, &str)], flags: &[&str]) -> Vec<u64> {
    let root: PathBuf = std::env::temp_dir().join(format!("nitpicker-ep-false-positives-{}-{check}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (name, source) in files {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, source).expect("write");
    }
    let out = root.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .args(["--errorprone-only", check])
        .args(flags)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&root);
    let mut found: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == check)
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    found.sort_unstable();
    found
}

const BDD: &str = "package org.mockito;

public class BDDMockito {
  public static <T> Then<T> then(T mock) { return null; }
  public interface Then<T> {
    T should();
  }
}
";

const RETURNS: &str = "package e;

import static org.mockito.BDDMockito.then;

import java.util.List;
import java.util.function.Function;

class T {
  Function<String, String> function;
  List<String> items;

  void verified() {
    then(function).should().apply(\"foo\");
  }

  boolean hasDefaultConstructor(Class<?> type) {
    try {
      type.getDeclaredConstructor();
      return true;
    } catch (NoSuchMethodException ex) {
      return false;
    }
  }

  List<String> getItems() { return items; }

  void load(T owner) {
    owner.getItems().size();
  }

  void dropped(List<String> list, Class<?> type, AutoCloseable resource) {
    try (resource) {
      type.getDeclaredConstructor();
    } catch (Exception e) {
      throw new IllegalStateException(e);
    }
    list.size();
    \"abc\".trim();
    type.getDeclaredConstructors();
  }

  void quiet(String s, List<String> list) {
    try {
      s.trim();
    } catch (RuntimeException e) {
    }
    try {
      list.size();
      list.isEmpty();
    } catch (RuntimeException e) {
    }
    this.getItems().size();
  }
}
";

#[test]
fn return_value_ignored_skips_bdd_verification_probes_and_lazy_loads() {
    let found = lines("ReturnValueIgnored", &[("org/mockito/BDDMockito.java", BDD), ("e/T.java", RETURNS)], &[]);
    assert_eq!(found, vec![33, 37, 38, 39, 44, 48, 49, 52]);
}
