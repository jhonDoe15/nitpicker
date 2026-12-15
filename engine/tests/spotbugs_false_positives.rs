//! SpotBugs detectors hardened against the false positives of #3900: each case pairs the shape that is no longer
//! reported with a twin that still is. These depart from SpotBugs on purpose (see "Known differences from SpotBugs"
//! in the engine README).
use std::process::Command;

fn lines(rule: &str, files: &[(&str, &str)]) -> Vec<(String, u64)> {
    lines_with(rule, files, &[])
}

fn lines_with(rule: &str, files: &[(&str, &str)], flags: &[&str]) -> Vec<(String, u64)> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-false-positives-{rule}-{run}-{}", std::process::id()));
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

const EXPOSED: &str = "package e;

import java.util.Date;
import java.util.List;

public class Exposed {
  public interface Session { void setAttribute(String key, Object value); }

  public static class Batch {
    private int size;
    public void setSize(int size) { this.size = size; }
  }

  public static class Point {
    private int x;
    public Point(Point other) { this.x = other.x; }
    public void setX(int x) { this.x = x; }
  }

  private final Batch batch = new Batch();
  private final Session session;
  private final Point point;
  private final Date date;
  private final List<String> names;
  private final int[] data;

  public Exposed(Session session, Point point, Date date, List<String> names, int[] data) {
    this.session = session;
    this.point = point;
    this.date = date;
    this.names = names;
    this.data = data;
  }

  public Batch getBatch() { return batch; }
  public Session session() { return session; }
  public Point point() { return point; }
  public Date date() { return date; }
  public List<String> names() { return names; }
  public int[] data() { return data; }
}
";

const BAG: &str = "package e;

public class Holder {
  public static class Bag extends java.util.ArrayList<String> {}
  private final Bag bag = new Bag();
  public Bag bag() { return bag; }
}
";

#[test]
fn exposure_patterns_report_only_values_the_caller_could_copy() {
    assert_eq!(lines("EI_EXPOSE_REP", &[("e/Holder.java", BAG)]), at("Holder.java", &[6]));
    let files = [("e/Exposed.java", EXPOSED)];
    assert_eq!(lines("EI_EXPOSE_REP2", &files), at("Exposed.java", &[29, 30, 31, 32]));
    let returned: Vec<(String, u64)> = lines("EI_EXPOSE_REP", &files).into_iter().filter(|row| row.1 > 34).collect();
    assert_eq!(returned, at("Exposed.java", &[37, 38, 39, 40]));
}

const BASE_RECORD: &str = "package e;

import jakarta.persistence.MappedSuperclass;

@MappedSuperclass
public class BaseRecord {
  Long id;

  public Object key() { return id; }

  @Override public boolean equals(Object o) {
    if (this == o) return true;
    if (o == null || key() == null || !getClass().isAssignableFrom(o.getClass())) return false;
    return key().equals(((BaseRecord) o).key());
  }

  @Override public int hashCode() { return key() == null ? 0 : key().hashCode(); }
}
";

const INVOICE: &str = "package e;

import jakarta.persistence.Entity;

@Entity
public class Invoice extends BaseRecord {
  public String number;
}
";

const RULES: &str = "package e;

import jakarta.persistence.Entity;

@Entity
public class Rule extends BaseRecord {
  public int scope;

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass() || !super.equals(o)) return false;
    return scope == ((Rule) o).scope;
  }

  @Override public int hashCode() { return 31 * super.hashCode() + scope; }
}
";

const OVERRIDE_RULE: &str = "package e;

@jakarta.persistence.Entity
public class OverrideRule extends Rule {
  public Invoice owner;
}
";

const STAND_IN: &str = "package e;

public class StandIn extends BaseRecord {
  public String kind;
}
";

const REF: &str = "package e;

import java.util.Objects;

public class Ref {
  public String id, name, kind;

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Ref r = (Ref) o;
    return Objects.equals(id, r.id) && Objects.equals(kind, r.kind);
  }

  @Override public int hashCode() { return Objects.hash(id, kind); }
}
";

const NODE_REF: &str = "package e;

public class NodeRef extends Ref {
  private String version;
}
";

const POINT: &str = "package e;

class Point {
  int x, y;

  @Override public boolean equals(Object o) {
    if (o == null || !getClass().equals(o.getClass())) return false;
    Point p = (Point) o;
    return x == p.x && y == p.y;
  }

  @Override public int hashCode() { return 31 * x + y; }
}

class ColorPoint extends Point {
  int color;
}
";

const NAMED: &str = "package e;

public class Named {
  public String id, name;

  @Override public boolean equals(Object o) {
    return o instanceof Named && id.equals(((Named) o).id);
  }

  @Override public int hashCode() { return id.hashCode(); }
}

class Labeled extends Named {
  String label;
}
";

const PERSISTENCE: [(&str, &str); 3] = [
    ("jakarta/persistence/Entity.java", "package jakarta.persistence;\n\npublic @interface Entity {}\n"),
    ("jakarta/persistence/MappedSuperclass.java", "package jakarta.persistence;\n\npublic @interface MappedSuperclass {}\n"),
    ("jakarta/persistence/Embeddable.java", "package jakarta.persistence;\n\npublic @interface Embeddable {}\n"),
];

fn equality_files() -> Vec<(&'static str, &'static str)> {
    let mut files = PERSISTENCE.to_vec();
    files.extend([
        ("e/BaseRecord.java", BASE_RECORD),
        ("e/Invoice.java", INVOICE),
        ("e/Rule.java", RULES),
        ("e/OverrideRule.java", OVERRIDE_RULE),
        ("e/StandIn.java", STAND_IN),
        ("e/Ref.java", REF),
        ("e/NodeRef.java", NODE_REF),
        ("e/Point.java", POINT),
        ("e/Named.java", NAMED),
    ]);
    files
}

/// #4044: entities inherit an id-based `equals` from their mapped base, and a key `equals` guarded by `getClass()`
/// leaves fields out on purpose. A class that borrows the entity base unmarked, a `getClass()` equals over all of
/// its class's fields and an `instanceof` equals over a key are still reported.
#[test]
fn equals_inherited_by_identity_design_is_not_reported() {
    let mut expected = at("Named.java", &[1]);
    expected.extend(at("Point.java", &[1]));
    expected.extend(at("StandIn.java", &[1]));
    assert_eq!(lines("EQ_DOESNT_OVERRIDE_EQUALS", &equality_files()), expected);
}

const COUNTERS: &str = "package e;

class Counters implements Runnable {
  int count;
  int from;
  int hits;
  int seen;

  public void run() {
    tally();
    use(count);
  }

  private void tally() {
    count++;
  }

  public int call() {
    normalize();
    return from;
  }

  private void normalize() {
    from = from - from % 10;
  }

  public void a() { bump(); }

  public int b() {
    bump();
    return hits;
  }

  private void bump() {
    hits++;
  }

  public void visit() {
    seen++;
  }

  public int total() { return seen; }

  private void use(int value) {}
}
";

/// #4057: a private method only `run()` or `call()` calls updates a field the caller reads, on the caller's thread.
/// A private method two entries call, and a counter another public method reads, are still reported.
#[test]
fn non_atomic_operations_on_one_thread_are_not_reported() {
    assert_eq!(lines("AT_", &[("e/Counters.java", COUNTERS)]), at("Counters.java", &[35, 39]));
}

const FLAGS: &str = "package e;

import java.util.concurrent.Executor;

class Flags implements Runnable {
  boolean done;
  boolean flag;
  boolean ready;

  public void run() {
    finish();
    use(done);
  }

  private void finish() {
    done = true;
  }

  public void work() {
    flag = true;
  }

  public void poll() { check(); }

  private void check() { use(flag); }

  public void start(Executor pool) {
    ready = true;
    watch();
    pool.execute(() -> watch());
  }

  private void watch() { use(ready); }

  private void use(boolean value) {}
}
";

/// #4058: a flag a private helper of `run()` sets and `run()` then reads is written and read on one thread. A
/// flag another entry reads through a private method, and one a lambda may read on another thread, are still
/// reported.
#[test]
fn stale_writes_read_on_the_writing_thread_are_not_reported() {
    assert_eq!(lines("AT_", &[("e/Flags.java", FLAGS)]), at("Flags.java", &[20, 28]));
}

/// `--spotbugs-exact` turns the hardening off: the shapes left out above come back, as SpotBugs reports them.
#[test]
fn spotbugs_exact_reports_what_the_hardening_leaves_out() {
    assert_eq!(lines_with("CT_CONSTRUCTOR_THROW", &[("e/Cache.java", CONSTRUCTORS)], &["--spotbugs-exact"]), at("Cache.java", &[8]));
    let exact = lines_with("PREDICTABLE_RANDOM", &[("e/Randoms.java", RANDOMS)], &["--spotbugs-exact"]);
    assert!(exact.len() > lines("PREDICTABLE_RANDOM", &[("e/Randoms.java", RANDOMS)]).len(), "{exact:?}");
    let equals = lines_with("EQ_DOESNT_OVERRIDE_EQUALS", &equality_files(), &["--spotbugs-exact"]);
    assert_eq!(equals.len(), 6, "{equals:?}");
    let counters = lines_with("AT_", &[("e/Counters.java", COUNTERS)], &["--spotbugs-exact"]);
    assert_eq!(counters, at("Counters.java", &[15, 24, 35, 39]));
    assert_eq!(lines_with("AT_", &[("e/Flags.java", FLAGS)], &["--spotbugs-exact"]), at("Flags.java", &[16, 20, 28]));
}
