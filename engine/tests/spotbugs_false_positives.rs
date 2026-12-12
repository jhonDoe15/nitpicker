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

const RANDOMS: &str = "package e;

import java.util.Random;
import java.util.concurrent.ThreadLocalRandom;

class Randoms {
  static final Random SEEDED = new Random(42L);
  private final Random random = new Random();

  long delay(long base) {
    return base + ThreadLocalRandom.current().nextLong(-base / 10, base / 10 + 1);
  }

  String bust(String url) { return url + \"?v=\" + Math.random(); }

  String token() { return Long.toHexString(new Random().nextLong()); }

  void fill() {
    byte[] salt = new byte[16];
    new Random().nextBytes(salt);
  }

  String verificationCode() {
    StringBuilder digits = new StringBuilder();
    for (int i = 0; i < 6; i++) {
      digits.append(random.nextInt(10));
    }
    return digits.toString();
  }

  static final long SEED = 7L;
  private final Random tokens = new Random(SEED);

  String resetCode() { return Long.toString(new Random(System.nanoTime()).nextLong()); }

  String generateOTPCode() { return \"\" + new Random().nextInt(); }

  void mail() {
    int n = (int) (Math.random() * 1e6);
    sendResetLink(n);
  }

  void sendResetLink(int n) {}

  static class PasswordGenerator {
    int next() { return new Random().nextInt(); }
  }
}
";

#[test]
fn predictable_random_reports_only_generators_that_may_make_a_secret() {
    assert_eq!(lines("PREDICTABLE_RANDOM", &[("e/Randoms.java", RANDOMS)]), at("Randoms.java", &[8, 16, 20, 34, 36, 39, 46]));
}

const HANDLER: &str = "package e;

import java.util.List;

public interface FieldHandler {
  int addFields(List<String> fields);
}
";

const DEFAULT_HANDLER: &str = "package e;

import java.util.List;

public class DefaultFieldHandler implements FieldHandler {
  public int addFields(List<String> fields) { return 2; }
}
";

const CALLER: &str = "package e;

import java.util.List;

class Caller {
  static int twice(int x) { return x * 2; }

  void run(FieldHandler handler, List<String> fields) {
    handler.addFields(fields);
    twice(2);
  }

  static class Hidden {
    public interface Calc { int calc(int x); }
  }

  static class Doubler implements Hidden.Calc {
    public int calc(int x) { return x * 2; }
  }

  void hidden(Hidden.Calc calc) {
    calc.calc(1);
  }
}
";

#[test]
fn no_side_effect_is_not_inferred_for_extension_points_from_one_implementation() {
    let files = [("e/FieldHandler.java", HANDLER), ("e/DefaultFieldHandler.java", DEFAULT_HANDLER), ("e/Caller.java", CALLER)];
    assert_eq!(lines("RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT", &files), at("Caller.java", &[10, 22]));
}

const SERVLET_REQUEST: &str = "package javax.servlet;

public interface ServletRequest {
  String getParameter(String name);
}
";

const REQUEST: &str = "package javax.servlet.http;

public interface HttpServletRequest extends javax.servlet.ServletRequest {}
";

const PATHS: &str = "package e;

import java.io.File;
import java.io.IOException;
import java.net.URL;
import javax.servlet.http.HttpServletRequest;

class Paths {
  private final URL endpoint;
  private final File file;

  Paths(URL endpoint, String directory) {
    this.endpoint = endpoint;
    this.file = new File(directory, \"state.lock\");
  }

  Object fetch() throws IOException {
    return endpoint.openConnection();
  }

  File requested(HttpServletRequest request) {
    return new File(request.getParameter(\"f\"));
  }

  Object proxied(HttpServletRequest request) throws IOException {
    return new URL(request.getParameter(\"u\")).openConnection();
  }

  File joined(HttpServletRequest request) {
    return new File(\"/d/\" + request.getParameter(\"a\"));
  }
}
";

#[test]
fn path_and_url_sinks_report_only_values_from_request_input() {
    let files = [
        ("javax/servlet/ServletRequest.java", SERVLET_REQUEST),
        ("javax/servlet/http/HttpServletRequest.java", REQUEST),
        ("e/Paths.java", PATHS),
    ];
    let mut found = lines("PATH_TRAVERSAL_IN", &files);
    found.extend(lines("URLCONNECTION_SSRF_FD", &files));
    assert_eq!(found, at("Paths.java", &[22, 30, 26]));
}
