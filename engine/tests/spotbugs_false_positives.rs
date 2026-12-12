//! SpotBugs detectors hardened against the false positives of #3900: each case pairs the shape that is no longer
//! reported with a twin that still is. These depart from SpotBugs on purpose (see "Known differences from SpotBugs"
//! in the engine README).
use std::process::Command;

fn lines(rule: &str, files: &[(&str, &str)]) -> Vec<(String, u64)> {
    lines_with(rule, files, &[])
}

fn lines_with(rule: &str, files: &[(&str, &str)], flags: &[&str]) -> Vec<(String, u64)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-false-positives-{rule}-{}-{}", flags.len(), std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (name, source) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, source).expect("write");
    }
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--out"])
        .arg(&out)
        .args(flags)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut found: Vec<(String, u64)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str().is_some_and(|name| name.starts_with(rule)))
        .map(|finding| (finding["file"].as_str().unwrap_or_default().rsplit('/').next().unwrap_or_default().to_string(), finding["line"].as_u64().expect("line")))
        .collect();
    found.sort();
    found
}

fn at(file: &str, lines: &[u64]) -> Vec<(String, u64)> {
    lines.iter().map(|line| (file.to_string(), *line)).collect()
}

const CONSTRUCTORS: &str = "package e;

class Cache {
  static Cache of(String key) { return new Cache(key); }

  private Cache(String key) {
    if (key.isEmpty()) {
      throw new IllegalArgumentException(key);
    }
  }
}
";

const OPEN: &str = "package e;

class Open {
  protected Open(String key) {
    if (key.isEmpty()) {
      throw new IllegalArgumentException(key);
    }
  }
}
";

const EXTENDED: &str = "package e;

class Outer {
  static class Base {
    private Base(String key) {
      if (key.isEmpty()) {
        throw new IllegalArgumentException(key);
      }
    }
  }

  static class Sub extends Base {
    Sub() { super(\"k\"); }
  }
}
";

const GENERATED: &str = "package e;

@lombok.AllArgsConstructor
class Generated {
  private final String key;

  private Generated(String key, int size) {
    if (key.isEmpty()) {
      throw new IllegalArgumentException(key);
    }
    this.key = key;
  }
}
";

#[test]
fn constructor_throw_skips_classes_nothing_outside_the_file_can_extend() {
    let files = [("e/Cache.java", CONSTRUCTORS), ("e/Open.java", OPEN), ("e/Outer.java", EXTENDED), ("e/Generated.java", GENERATED)];
    let mut expected = at("Generated.java", &[9]);
    expected.extend(at("Open.java", &[6]));
    expected.extend(at("Outer.java", &[7]));
    assert_eq!(lines("CT_CONSTRUCTOR_THROW", &files), expected);
}
