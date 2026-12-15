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

import jakarta.persistence.Id;
import jakarta.persistence.MappedSuperclass;

@MappedSuperclass
public class BaseRecord {
  @Id Long id;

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

const ADDRESS: &str = "package e;

@jakarta.persistence.Embeddable
public class Address extends BaseRecord {
  public String street;
}
";

const AUDITED: &str = "package e;

@jakarta.persistence.MappedSuperclass
public class Audited extends BaseRecord {
  public String by;
}
";

const LEGACY_BASE: &str = "package e;

@javax.persistence.MappedSuperclass
public class LegacyBase {
  @javax.persistence.Id
  public Long id;

  @Override public boolean equals(Object o) {
    return o instanceof LegacyBase && id != null && id.equals(((LegacyBase) o).id);
  }

  @Override public int hashCode() { return id == null ? 0 : id.hashCode(); }
}
";

const LEGACY_INVOICE: &str = "package e;

@javax.persistence.Entity
public class LegacyInvoice extends LegacyBase {
  public String number;
}
";

const HIDDEN: &str = "package e;

import jakarta.persistence.Id;
import jakarta.persistence.MappedSuperclass;

@MappedSuperclass
class Hidden {
  @Id Long id;

  @Override public boolean equals(Object o) {
    return o instanceof Hidden && id != null && id.equals(((Hidden) o).id);
  }

  @Override public int hashCode() { return id == null ? 0 : id.hashCode(); }
}
";

const EXPOSED_BASE: &str = "package e;

public class Exposed extends Hidden {}
";

const ORDER: &str = "package e;

@jakarta.persistence.Entity
public class Order extends Exposed {
  public String note;
}
";

const STAND_IN: &str = "package e;

public class StandIn extends BaseRecord {
  public String kind;
}
";

const NAMED: &str = "package e;

@jakarta.persistence.MappedSuperclass
public class Named {
  public String name;

  @Override public boolean equals(Object o) {
    return o instanceof Named && name.equals(((Named) o).name);
  }

  @Override public int hashCode() { return name.hashCode(); }
}
";

const PRODUCT: &str = "package e;

@jakarta.persistence.Entity
public class Product extends Named {
  @jakarta.persistence.Id
  public Long id;
}
";

const VALUE: &str = "package e;

public class Value {
  @jakarta.persistence.Id
  public Long id;

  @Override public boolean equals(Object o) {
    return o instanceof Value && id != null && id.equals(((Value) o).id);
  }

  @Override public int hashCode() { return id == null ? 0 : id.hashCode(); }
}
";

const MID: &str = "package e;

@jakarta.persistence.MappedSuperclass
public class Mid extends Value {}
";

const ITEM: &str = "package e;

@jakarta.persistence.Entity
public class Item extends Mid {
  public String label;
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

const HANDLE: &str = "package e;

public class Handle {
  private String id;
  private String name;

  public String getId() { return id; }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    return getId().equals(((Handle) o).getId());
  }

  @Override public int hashCode() { return id.hashCode(); }
}
";

const NAMED_HANDLE: &str = "package e;

public class NamedHandle extends Handle {
  String extra;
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

const TAGGED: &str = "package e;

public class Tagged {
  public String id, name;

  @Override public boolean equals(Object o) {
    return o instanceof Tagged && id.equals(((Tagged) o).id);
  }

  @Override public int hashCode() { return id.hashCode(); }
}

class Labeled extends Tagged {
  String label;
}
";

const PERSON: &str = "package e;

public class Person {
  private String id;
  private String name;

  String getName() { return name; }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Person p = (Person) o;
    return id.equals(p.id) && getName().equals(p.getName());
  }

  @Override public int hashCode() { return id.hashCode(); }
}

class Employee extends Person {
  String dept;
}
";

const MONEY: &str = "package e;

public class Money {
  long amount;
  String currency;
  private transient int hash;

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Money m = (Money) o;
    return amount == m.amount && currency.equals(m.currency);
  }

  @Override public int hashCode() { return hash == 0 ? hash = currency.hashCode() : hash; }
}

class TaxedMoney extends Money {
  int rate;
}
";

const SLOT: &str = "package e;

public class Slot {
  String id;
  String label;

  boolean near(Slot other) { return label.length() == other.label.length(); }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Slot s = (Slot) o;
    return id.equals(s.id) && near(s);
  }

  @Override public int hashCode() { return id.hashCode(); }
}

class Gadget extends Slot {
  int size;
}
";

const PERSISTENCE: [(&str, &str); 7] = [
    ("jakarta/persistence/Entity.java", "package jakarta.persistence;\n\npublic @interface Entity {}\n"),
    ("jakarta/persistence/MappedSuperclass.java", "package jakarta.persistence;\n\npublic @interface MappedSuperclass {}\n"),
    ("jakarta/persistence/Embeddable.java", "package jakarta.persistence;\n\npublic @interface Embeddable {}\n"),
    ("jakarta/persistence/Id.java", "package jakarta.persistence;\n\npublic @interface Id {}\n"),
    ("javax/persistence/Entity.java", "package javax.persistence;\n\npublic @interface Entity {}\n"),
    ("javax/persistence/MappedSuperclass.java", "package javax.persistence;\n\npublic @interface MappedSuperclass {}\n"),
    ("javax/persistence/Id.java", "package javax.persistence;\n\npublic @interface Id {}\n"),
];

fn equality_files() -> Vec<(&'static str, &'static str)> {
    let mut files = PERSISTENCE.to_vec();
    files.extend([
        ("e/BaseRecord.java", BASE_RECORD),
        ("e/Invoice.java", INVOICE),
        ("e/Address.java", ADDRESS),
        ("e/Audited.java", AUDITED),
        ("e/LegacyBase.java", LEGACY_BASE),
        ("e/LegacyInvoice.java", LEGACY_INVOICE),
        ("e/Hidden.java", HIDDEN),
        ("e/Exposed.java", EXPOSED_BASE),
        ("e/Order.java", ORDER),
        ("e/StandIn.java", STAND_IN),
        ("e/Named.java", NAMED),
        ("e/Product.java", PRODUCT),
        ("e/Value.java", VALUE),
        ("e/Mid.java", MID),
        ("e/Item.java", ITEM),
        ("e/Rule.java", RULES),
        ("e/OverrideRule.java", OVERRIDE_RULE),
        ("e/Ref.java", REF),
        ("e/NodeRef.java", NODE_REF),
        ("e/Handle.java", HANDLE),
        ("e/NamedHandle.java", NAMED_HANDLE),
        ("e/Point.java", POINT),
        ("e/Tagged.java", TAGGED),
        ("e/Person.java", PERSON),
        ("e/Money.java", MONEY),
        ("e/Slot.java", SLOT),
    ]);
    files
}

fn classes(names: &[&str]) -> Vec<(String, u64)> {
    let mut found: Vec<(String, u64)> = names.iter().map(|name| (name.to_string(), 1)).collect();
    found.sort();
    found
}

const EQUALS_REPORTED: &[&str] = &["Item.java", "Money.java", "OverrideRule.java", "Person.java", "Point.java", "Product.java", "Slot.java", "StandIn.java", "Tagged.java"];
const EQUALS_BY_DESIGN: &[&str] = &["Address.java", "Audited.java", "Invoice.java", "LegacyInvoice.java", "NamedHandle.java", "NodeRef.java", "Order.java"];

/// #4044, read closed from the source of the class that declares `equals`. No longer reported: an `@Entity`,
/// `@Embeddable` or `@MappedSuperclass` (jakarta or javax) inheriting an `equals` that a mapped class declares and
/// that compares only its `@Id` field (directly or through a getter), also when javac names a public subclass for a
/// hidden declaring base; and a `getClass()` equals over a strict subset of its class's state, directly or through
/// a getter. Still reported: an unmarked class on the entity base, a value `equals` on a mapped base, an id
/// `equals` declared above the mapped classes in an unmarked one, an `equals` that calls `super.equals`, one over
/// all fields (directly, through a getter, or all but a `transient` cache), an `instanceof` key, and one that calls
/// a method it cannot read through.
#[test]
fn equals_inherited_by_identity_design_is_not_reported() {
    assert_eq!(lines("EQ_DOESNT_OVERRIDE_EQUALS", &equality_files()), classes(EQUALS_REPORTED));
}

const COUNTERS: &str = "package e;

class Counters implements Runnable {
  int count;
  int hits;
  int shared;
  int seen;

  public void run() {
    tally();
    use(count);
  }

  private void tally() {
    count++;
  }

  public int hit() {
    bump();
    return hits;
  }

  private void bump() {
    hits++;
  }

  public void a() { grow(); }

  public int b() {
    grow();
    return shared;
  }

  private void grow() {
    shared++;
  }

  public void visit() {
    seen++;
  }

  public int total() { return seen; }

  private void use(int value) {}
}
";

const MEASURE: &str = "package e;

import java.util.concurrent.Callable;
import java.util.concurrent.atomic.AtomicInteger;

class Measure implements Callable<Integer> {
  final AtomicInteger runs = new AtomicInteger();
  int from;

  public Integer call() {
    normalize();
    return from;
  }

  private void normalize() {
    from = from - from % 10;
  }
}
";

const LOOP: &str = "package e;

import java.util.concurrent.atomic.AtomicInteger;

class Loop {
  final AtomicInteger ticks = new AtomicInteger();
  int steps;

  public void run() {
    step();
    use(steps);
  }

  private void step() {
    steps++;
  }

  private void use(int value) {}
}
";

const SAMPLER: &str = "package e;

class Sampler implements Runnable {
  long last;

  public void run() {
    stamp();
    use(last);
  }

  private void stamp() {
    last = System.nanoTime();
  }

  private void use(long value) {}
}
";

const CLOCK: &str = "package e;

class Clock implements Runnable {
  long last;

  public void run() {
    stamp();
  }

  private void stamp() {
    last = System.nanoTime();
  }

  public long last() { return last; }
}
";

const WORKER: &str = "package e;

class Worker extends Thread {
  boolean stopped;

  @Override public void run() {
    halt();
    use(stopped);
  }

  private void halt() {
    stopped = true;
  }

  private void use(boolean value) {}
}
";

const FLAGS: &str = "package e;

import java.util.concurrent.Executor;

class Flags implements Runnable {
  boolean done;
  boolean flag;
  boolean ready;
  boolean seen;
  boolean checked;
  Executor pool;

  public void run() {
    finish();
    use(done);
    ready = true;
    watch();
    pool.execute(() -> watch());
    seen = true;
    peek();
    pool.execute(this::peek);
    checked = true;
    glance();
    pool.execute(new Runnable() {
      public void run() { glance(); }
    });
  }

  private void finish() {
    done = true;
  }

  public void work() {
    flag = true;
  }

  public void poll() { check(); }

  private void check() { use(flag); }

  private void watch() { use(ready); }

  private void peek() { use(seen); }

  private void glance() { use(checked); }

  private void use(boolean value) {}
}
";

/// #4057: a private helper only a job's entry calls, `run()` of a `Runnable` or `call()` of a `Callable`, updates a
/// field the entry reads, on the job's thread. Still reported: a plain public entry (`hit()`), a helper two entries
/// call, a counter another public method reads, and `run()` of a class that is no `Runnable`.
#[test]
fn non_atomic_operations_on_a_job_thread_are_not_reported() {
    assert_eq!(lines("AT_", &[("e/Counters.java", COUNTERS), ("e/Measure.java", MEASURE), ("e/Loop.java", LOOP)]), [at("Counters.java", &[24, 35, 39]), at("Loop.java", &[15]), at("Measure.java", &[])].concat());
}

/// #4057, the sibling AT_NONATOMIC_64BIT_PRIMITIVE: a `long` a job's private helper writes and `run()` reads is one
/// thread. Still reported: the same write read by a public getter.
#[test]
fn non_atomic_64bit_writes_on_a_job_thread_are_not_reported() {
    assert_eq!(lines("AT_", &[("e/Sampler.java", SAMPLER), ("e/Clock.java", CLOCK)]), [at("Clock.java", &[11]), at("Sampler.java", &[])].concat());
}

/// #4058: a flag a private helper of `run()` sets and `run()` reads, in a `Runnable` or a `Thread`, is one thread.
/// Still reported: a flag another entry reads through a private method, and one a lambda, a method reference or an
/// anonymous class may read on another thread.
#[test]
fn stale_writes_read_on_the_job_thread_are_not_reported() {
    assert_eq!(lines("AT_", &[("e/Worker.java", WORKER), ("e/Flags.java", FLAGS)]), [at("Flags.java", &[16, 19, 22, 34]), at("Worker.java", &[])].concat());
}

const OUTER: &str = "package e;

public class Outer {
  final Job job = new Job();

  void poke() {
    job.tally();
  }

  class Job implements Runnable {
    int count;

    public void run() {
      tally();
      use(count);
    }

    private void tally() {
      count++;
    }

    private void use(int value) {}
  }
}
";

const RELAY: &str = "package e;

public class Relay {
  final Task task = new Task();

  void now() {
    task.run();
  }

  class Task implements Runnable {
    int count;

    public void run() {
      tally();
      use(count);
    }

    private void tally() {
      count++;
    }

    private void use(int value) {}
  }
}
";

const QUIET: &str = "package e;

public class Quiet {
  final Job job = new Job();

  int size() {
    return 0;
  }

  class Job implements Runnable {
    int count;

    public void run() {
      tally();
      use(count);
    }

    private void tally() {
      count++;
    }

    private void use(int value) {}
  }
}
";

const KICK: &str = "package e;

public class Kick {
  static class Starter {
    void kick(Pump p) {
      p.tick();
    }
  }

  static class Pump implements Runnable {
    int count;

    public void run() {
      tick();
      use(count);
    }

    private void tick() {
      count++;
    }

    private void use(int value) {}
  }
}
";

const POLLER: &str = "package e;

class Poller implements Runnable {
  int count;

  public void run() {
    tally();
    use(count);
  }

  public void now() {
    run();
  }

  private void tally() {
    count++;
  }

  private void use(int value) {}
}
";

fn reached_files() -> Vec<(&'static str, &'static str)> {
    vec![("e/Outer.java", OUTER), ("e/Relay.java", RELAY), ("e/Quiet.java", QUIET), ("e/Kick.java", KICK), ("e/Poller.java", POLLER)]
}

/// #4057: a nested job's private helper only its `run()` calls is one thread with it. Still reported: the same
/// helper called by the enclosing class or a sibling nested class (Java lets both call it), and a job whose `run()`
/// the class itself or its enclosing class calls directly, on the caller's thread.
#[test]
fn job_entries_reached_from_other_code_of_the_file_are_reported() {
    assert_eq!(lines("AT_", &reached_files()), [at("Kick.java", &[19]), at("Outer.java", &[19]), at("Poller.java", &[16]), at("Relay.java", &[19])].concat());
}

/// `--spotbugs-exact` turns the hardening off: the shapes left out above come back, as SpotBugs reports them.
#[test]
fn spotbugs_exact_reports_what_the_hardening_leaves_out() {
    assert_eq!(lines_with("CT_CONSTRUCTOR_THROW", &[("e/Cache.java", CONSTRUCTORS)], &["--spotbugs-exact"]), at("Cache.java", &[8]));
    let exact = lines_with("PREDICTABLE_RANDOM", &[("e/Randoms.java", RANDOMS)], &["--spotbugs-exact"]);
    assert!(exact.len() > lines("PREDICTABLE_RANDOM", &[("e/Randoms.java", RANDOMS)]).len(), "{exact:?}");
    let equals = lines_with("EQ_DOESNT_OVERRIDE_EQUALS", &equality_files(), &["--spotbugs-exact"]);
    assert_eq!(equals, classes(&[EQUALS_REPORTED, EQUALS_BY_DESIGN].concat()));
    assert_eq!(lines_with("AT_", &[("e/Counters.java", COUNTERS), ("e/Measure.java", MEASURE), ("e/Loop.java", LOOP)], &["--spotbugs-exact"]), [at("Counters.java", &[15, 24, 35, 39]), at("Loop.java", &[15]), at("Measure.java", &[16])].concat());
    assert_eq!(lines_with("AT_", &[("e/Sampler.java", SAMPLER), ("e/Clock.java", CLOCK)], &["--spotbugs-exact"]), [at("Clock.java", &[11]), at("Sampler.java", &[12])].concat());
    assert_eq!(lines_with("AT_", &[("e/Worker.java", WORKER), ("e/Flags.java", FLAGS)], &["--spotbugs-exact"]), [at("Flags.java", &[16, 19, 22, 30, 34]), at("Worker.java", &[12])].concat());
    assert_eq!(lines_with("AT_", &reached_files(), &["--spotbugs-exact"]), [at("Kick.java", &[19]), at("Outer.java", &[19]), at("Poller.java", &[16]), at("Quiet.java", &[19]), at("Relay.java", &[19])].concat());
}
