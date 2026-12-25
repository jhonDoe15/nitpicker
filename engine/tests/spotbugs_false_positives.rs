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
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-false-positives-{rule}-{run}-{}",
        std::process::id()
    ));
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
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut found: Vec<(String, u64)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str().is_some_and(|name| name.starts_with(rule)))
        .map(|finding| {
            (
                finding["file"]
                    .as_str()
                    .unwrap_or_default()
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .to_string(),
                finding["line"].as_u64().expect("line"),
            )
        })
        .collect();
    found.sort();
    found
}

/// Expected findings in the order `lines_with` returns them.
fn sorted(mut found: Vec<(String, u64)>) -> Vec<(String, u64)> {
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
    let files = [
        ("e/Cache.java", CONSTRUCTORS),
        ("e/Open.java", OPEN),
        ("e/Outer.java", EXTENDED),
        ("e/Generated.java", GENERATED),
    ];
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
    assert_eq!(
        lines("PREDICTABLE_RANDOM", &[("e/Randoms.java", RANDOMS)]),
        at("Randoms.java", &[8, 16, 20, 34, 36, 39, 46])
    );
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
    let files = [
        ("e/FieldHandler.java", HANDLER),
        ("e/DefaultFieldHandler.java", DEFAULT_HANDLER),
        ("e/Caller.java", CALLER),
    ];
    assert_eq!(
        lines("RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT", &files),
        at("Caller.java", &[10, 22])
    );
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
    assert_eq!(
        lines("EI_EXPOSE_REP", &[("e/Holder.java", BAG)]),
        at("Holder.java", &[6])
    );
    let files = [("e/Exposed.java", EXPOSED)];
    assert_eq!(lines("EI_EXPOSE_REP2", &files), at("Exposed.java", &[29, 30, 31, 32]));
    let returned: Vec<(String, u64)> = lines("EI_EXPOSE_REP", &files)
        .into_iter()
        .filter(|row| row.1 > 34)
        .collect();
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
  public String serialNo;
}
";

const ADDRESS: &str = "package e;

@jakarta.persistence.Embeddable
public class Bookplate extends BaseRecord {
  public String verge;
}
";

const AUDITED: &str = "package e;

@jakarta.persistence.MappedSuperclass
public class Inspected extends BaseRecord {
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
  public String serialNo;
}
";

const HIDDEN: &str = "package e;

import jakarta.persistence.Id;
import jakarta.persistence.MappedSuperclass;

@MappedSuperclass
class Veiled {
  @Id Long id;

  @Override public boolean equals(Object o) {
    return o instanceof Veiled && id != null && id.equals(((Veiled) o).id);
  }

  @Override public int hashCode() { return id == null ? 0 : id.hashCode(); }
}
";

const EXPOSED_BASE: &str = "package e;

public class Unveiled extends Veiled {}
";

const ORDER: &str = "package e;

@jakarta.persistence.Entity
public class Ordinance extends Unveiled {
  public String jot;
}
";

const STAND_IN: &str = "package e;

public class StandIn extends BaseRecord {
  public String genre;
}
";

const NAMED: &str = "package e;

@jakarta.persistence.MappedSuperclass
public class Tenet {
  public String name;

  @Override public boolean equals(Object o) {
    return o instanceof Tenet && name.equals(((Tenet) o).name);
  }

  @Override public int hashCode() { return name.hashCode(); }
}
";

const PRODUCT: &str = "package e;

@jakarta.persistence.Entity
public class Merch extends Tenet {
  @jakarta.persistence.Id
  public Long id;
}
";

const VALUE: &str = "package e;

public class Pebble {
  @jakarta.persistence.Id
  public Long id;

  @Override public boolean equals(Object o) {
    return o instanceof Pebble && id != null && id.equals(((Pebble) o).id);
  }

  @Override public int hashCode() { return id == null ? 0 : id.hashCode(); }
}
";

const MID: &str = "package e;

@jakarta.persistence.MappedSuperclass
public class Middling extends Pebble {}
";

const ITEM: &str = "package e;

@jakarta.persistence.Entity
public class Gizmo extends Middling {
  public String legend;
}
";

const RULES: &str = "package e;

import jakarta.persistence.Entity;

@Entity
public class Precept extends BaseRecord {
  public int ambit;

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass() || !super.equals(o)) return false;
    return ambit == ((Precept) o).ambit;
  }

  @Override public int hashCode() { return 31 * super.hashCode() + ambit; }
}
";

const OVERRIDE_RULE: &str = "package e;

@jakarta.persistence.Entity
public class OverridePrecept extends Precept {
  public Invoice steward;
}
";

const REF: &str = "package e;

import java.util.Objects;

public class Bond {
  private String id, name, genre;

  void retitle(String name) { this.name = name; }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Bond r = (Bond) o;
    return Objects.equals(id, r.id) && Objects.equals(genre, r.genre);
  }

  @Override public int hashCode() { return Objects.hash(id, genre); }
}
";

const NODE_REF: &str = "package e;

public class NodeBond extends Bond {
  private String imprint;
}
";

const HANDLE: &str = "package e;

public class Tether {
  private String id;
  private String name;

  void retitle(String name) { this.name = name; }

  public String keyOf() { return id; }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    return keyOf().equals(((Tether) o).keyOf());
  }

  @Override public int hashCode() { return id.hashCode(); }
}
";

const NAMED_HANDLE: &str = "package e;

public class NamedTether extends Tether {
  String remnant;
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
  int tinge;
}
";

const TAGGED: &str = "package e;

public class Lapis {
  public String id, name;

  @Override public boolean equals(Object o) {
    return o instanceof Lapis && id.equals(((Lapis) o).id);
  }

  @Override public int hashCode() { return id.hashCode(); }
}

class Pennant extends Lapis {
  String legend;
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
  long mass;
  String currency;
  private transient int hash;

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Money m = (Money) o;
    return mass == m.mass && currency.equals(m.currency);
  }

  @Override public int hashCode() { return hash == 0 ? hash = currency.hashCode() : hash; }
}

class TaxedMoney extends Money {
  int tilt;
}
";

const SLOT: &str = "package e;

public class Nook {
  String id;
  String legend;

  boolean abuts(Nook other) { return legend.length() == other.legend.length(); }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Nook s = (Nook) o;
    return id.equals(s.id) && abuts(s);
  }

  @Override public int hashCode() { return id.hashCode(); }
}

class Gadget extends Nook {
  int size;
}
";

const LINK: &str = "package e;

public class Cog {
  String id;
  String name;

  void retitle(String name) { this.name = name; }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Cog l = (Cog) o;
    return id != null && equals(l);
  }

  private boolean equals(Cog l) { return id.equals(l.id) && name.equals(l.name); }

  @Override public int hashCode() { return id.hashCode(); }
}

class WeightedCog extends Cog {
  int heft;
}
";

const GRADE: &str = "package e;

public class Grade {
  int rank;
  String jot;

  void scribble(String jot) { this.jot = jot; }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    return compare((Grade) o) == 0;
  }

  private int compare(Grade g) { return Integer.compare(rank, g.rank) + jot.compareTo(g.jot); }

  @Override public int hashCode() { return rank; }
}

class FinalGrade extends Grade {
  boolean inked;
}
";

const VEC: &str = "package e;

public class Vec {
  int x, y;
  private int hash;

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Vec p = (Vec) o;
    return x == p.x && y == p.y;
  }

  @Override public int hashCode() {
    int h = hash;
    if (h == 0) {
      h = 31 * x + y;
      hash = h;
    }
    return h;
  }
}

class ColorVec extends Vec {
  int tinge;
}
";

const BADGE: &str = "package e;

public class Badge {
  String id;
  String name;

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    return id.equals(((Badge) o).id);
  }

  @Override public int hashCode() { return id.hashCode(); }
}

class Brooch extends Badge {
  int size;
}
";

const SPAN: &str = "package e;

public class Sector {
  int start, end, length;

  Sector(int start, int end) {
    this.start = start;
    this.end = end;
    this.length = end - start;
  }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Sector s = (Sector) o;
    return start == s.start && end == s.end;
  }

  @Override public int hashCode() { return 31 * start + end; }
}

class WideSector extends Sector {
  int heft;

  WideSector() { super(0, 1); }
}
";

const SAMPLE: &str = "package e;

import java.util.Objects;

public class Specimen {
  private long at;
  private double rank;
  private String motto;
  private String wellspring;

  void relabel(String wellspring) { this.wellspring = wellspring; }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Specimen s = (Specimen) o;
    return Long.compare(at, s.at) == 0 && Double.compare(rank, s.rank) == 0 && Objects.deepEquals(motto, s.motto);
  }

  @Override public int hashCode() { return Long.hashCode(at); }
}

class TimedSpecimen extends Specimen {
  int tocks;
}
";

const KEYED_BASE: &str = "package e;

import jakarta.persistence.EmbeddedId;
import jakarta.persistence.MappedSuperclass;

@MappedSuperclass
public class KeyedBase {
  @EmbeddedId Pk keyPart;

  @Override public boolean equals(Object o) {
    return o instanceof KeyedBase && keyPart.equals(((KeyedBase) o).keyPart);
  }

  @Override public int hashCode() { return keyPart.hashCode(); }
}
";

const LINE: &str = "package e;

@jakarta.persistence.Entity
public class Weft extends KeyedBase {
  String jot;
}
";

const LOOSE_BASE: &str = "package e;

@jakarta.persistence.MappedSuperclass
public class LooseBase {
  Pk keyPart;

  @Override public boolean equals(Object o) {
    return o instanceof LooseBase && keyPart.equals(((LooseBase) o).keyPart);
  }

  @Override public int hashCode() { return keyPart.hashCode(); }
}
";

const LOOSE_LINE: &str = "package e;

@jakarta.persistence.Entity
public class LooseLine extends LooseBase {
  String jot;
}
";

const PK: &str = "package e;

@jakarta.persistence.Embeddable
public class Pk {
  long left, right;
}
";

const STREAMER: &str = "package e;

public class Streamer {
  int prow, stern, beam;

  Streamer(int prow, int beam) {
    this.prow = prow;
    this.beam = beam;
    this.stern = prow + beam;
  }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Streamer s = (Streamer) o;
    return prow == s.prow && stern == s.stern;
  }

  @Override public int hashCode() { return 31 * prow + stern; }
}

class GiltStreamer extends Streamer {
  int heft;

  GiltStreamer() { super(0, 1); }
}
";

const LOCKET: &str = "package e;

public class Locket {
  private Object nub;
  private String motto;

  Locket(Object nub, String motto) {
    this.nub = nub;
    this.motto = motto;
  }

  @Override public boolean equals(Object o) {
    if (!(o instanceof Locket)) return false;
    Locket l = (Locket) o;
    return nub.getClass() == l.nub.getClass() && nub.equals(l.nub);
  }

  @Override public int hashCode() { return nub.hashCode(); }
}

class Bauble extends Locket {
  private String kernel;

  Bauble() { super(1, null); }
}
";

const ALMANAC: &str = "package e;

public class Almanac extends java.util.Date {
  int lull;
}
";

const PENNON: &str = "package e;

public class Pennon {
  int prow, stern, beam;

  Pennon(int prow, int beam) {
    this.prow = prow;
    this.beam = beam;
    this.stern = this.prow + this.beam;
  }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Pennon p = (Pennon) o;
    return prow == p.prow && stern == p.stern;
  }

  @Override public int hashCode() { return 31 * prow + stern; }
}

class LongPennon extends Pennon {
  int heft;

  LongPennon() { super(0, 1); }
}
";

const GROMMET: &str = "package e;

public class Grommet {
  private String id;
  private String name;

  Grommet(String id, String name) {
    this.id = id;
    this.name = name;
  }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    return id.equals(((Grommet) o).id);
  }

  @Override public int hashCode() { return id.hashCode(); }
}

class Eyelet extends Grommet {
  private int size;

  Eyelet() { super(null, null); }

  @Override public int hashCode() { return 31 * super.hashCode() + size; }
}
";

const SCONCE: &str = "package e;

@jakarta.persistence.Entity
public class Sconce extends BaseRecord {
  String wick;

  @Override public int hashCode() { return wick.hashCode(); }
}
";

const QUOIN: &str = "package e;

public class Quoin {
  private int start;
  private int end;
  private int width;

  Quoin(int start, int end, int width) {
    this.start = start;
    this.end = end;
    this.width = width;
  }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Quoin q = (Quoin) o;
    return start == q.start && end == q.end;
  }

  @Override public int hashCode() { return 31 * start + end; }
}

class WideQuoin extends Quoin {
  int heft;

  WideQuoin() { super(0, 1, 2); }
}
";
const TENON: &str = "package e;

public class Tenon {
  private int start;
  private int end;
  private int width;

  Tenon(int start, int end, int width) {
    this.start = start;
    this.end = end;
    this.width = width;
  }

  void deferTo(int to) {
    Runnable task = () -> { end = to; };
    task.run();
  }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Tenon q = (Tenon) o;
    return start == q.start && end == q.end;
  }

  @Override public int hashCode() { return 31 * start + end; }
}

class WideTenon extends Tenon {
  int heft;

  WideTenon() { super(0, 1, 2); }
}
";
const MORTISE: &str = "package e;

public class Mortise {
  private int start;
  private int end;
  private int width;

  Mortise(int start, int end, int width) {
    this.start = start;
    this.end = end;
    this.width = end;
  }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Mortise q = (Mortise) o;
    return start == q.start && end == q.end;
  }

  @Override public int hashCode() { return 31 * start + end; }
}

class WideMortise extends Mortise {
  int heft;

  WideMortise() { super(0, 1, 2); }
}
";
const PURLIN: &str = "package e;

public class Purlin {
  private int start = 0;
  private int hash;
  private int end;
  private int width;

  Purlin(int start, int end, int width) {
    this.start = start;
    this.end = end;
    this.width = width;
  }

  void zeroEnd() { end = 0; }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Purlin q = (Purlin) o;
    return start == q.start && end == q.end;
  }

  @Override public int hashCode() {
    hash = 31 * start + end;
    return hash;
  }
}

class WidePurlin extends Purlin {
  int heft;

  WidePurlin() { super(0, 1, 2); }
}
";
const SLUICE: &str = "package e;

public class Sluice {
  private int start;
  private int end;
  private int width;

  Sluice(int start, int end, int width) {
    this.start = start;
    this.end = end;
    this.width = width;
  }

  void stretch() { end += 1; }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Sluice q = (Sluice) o;
    return start == q.start && end == q.end;
  }

  @Override public int hashCode() { return 31 * start + end; }
}

class WideSluice extends Sluice {
  int heft;

  WideSluice() { super(0, 1, 2); }
}
";
const WEIR: &str = "package e;

public class Weir {
  private int start;
  private int end;
  private int width;

  Weir(int start, int end, int width) {
    this.start = start;
    this.end = end;
    this.width = width;
  }

  void nudge() { end++; }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Weir q = (Weir) o;
    return start == q.start && end == q.end;
  }

  @Override public int hashCode() { return 31 * start + end; }
}

class WideWeir extends Weir {
  int heft;

  WideWeir() { super(0, 1, 2); }
}
";
const CULVERT: &str = "package e;

public class Culvert {
  private int start;
  private int end;
  private int width;

  Culvert(int start, int end, int width) {
    this.start = start;
    this.end = end;
    this.width = width;
  }

  void snug() { end = tilt(); }

  private int tilt() { return start + width; }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Culvert q = (Culvert) o;
    return start == q.start && end == q.end;
  }

  @Override public int hashCode() { return 31 * start + end; }
}

class WideCulvert extends Culvert {
  int heft;

  WideCulvert() { super(0, 1, 2); }
}
";
const FLUME: &str = "package e;

public class Flume {
  private int start;
  private int end;
  private int width;

  Flume(int start, int end, int width) {
    this.start = start;
    this.end = end;
    this.width = width;
  }

  void brim(int roof) { end = Math.min(roof, 9); }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Flume q = (Flume) o;
    return start == q.start && end == q.end;
  }

  @Override public int hashCode() { return 31 * start + end; }
}

class WideFlume extends Flume {
  int heft;

  WideFlume() { super(0, 1, 2); }
}
";
const DOWEL: &str = "package e;

public class Dowel {
  private int start;
  private int end;
  private int width;

  Dowel(int start, int end, int width) {
    this.start = start;
    this.end = end;
    this.width = width;
  }

  void slide(int by) {
    int next = by;
    end = next;
  }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Dowel q = (Dowel) o;
    return start == q.start && end == q.end;
  }

  @Override public int hashCode() { return 31 * start + end; }
}

class WideDowel extends Dowel {
  int heft;

  WideDowel() { super(0, 1, 2); }
}
";
const SPILLWAY: &str = "package e;

public class Spillway {
  private int start;
  private int end;
  private int width;

  Spillway(int start, int end, int width) {
    this.width = width;
    cleat(start, width);
  }

  private void cleat(int low, int wide) {
    this.start = low;
    this.end = low + wide;
  }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Spillway q = (Spillway) o;
    return start == q.start && end == q.end;
  }

  @Override public int hashCode() { return 31 * start + end; }
}

class WideSpillway extends Spillway {
  int heft;

  WideSpillway() { super(0, 1, 2); }
}
";
const PENSTOCK: &str = "package e;

public class Penstock {
  private int start;
  private int width;
  private int end = width;

  Penstock(int start, int end, int width) {
    this.start = start;
    this.width = width;
  }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Penstock q = (Penstock) o;
    return start == q.start && end == q.end;
  }

  @Override public int hashCode() { return 31 * start + end; }
}

class WidePenstock extends Penstock {
  int heft;

  WidePenstock() { super(0, 1, 2); }
}
";
const GUSSET: &str = "package e;

public class Gusset {
  private int start;
  int end;
  private int width;

  Gusset(int start, int end, int width) {
    this.start = start;
    this.end = end;
    this.width = width;
  }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Gusset q = (Gusset) o;
    return start == q.start && end == q.end;
  }

  @Override public int hashCode() { return 31 * start + end; }
}

class WideGusset extends Gusset {
  int heft;

  WideGusset() { super(0, 1, 2); }
}
";
const JOIST: &str = "package e;

public class Joist {
  private int start;
  private int end;
  int width;

  Joist(int start, int end, int width) {
    this.start = start;
    this.end = end;
    this.width = width;
  }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Joist q = (Joist) o;
    return start == q.start && end == q.end;
  }

  @Override public int hashCode() { return 31 * start + end; }
}

class WideJoist extends Joist {
  int heft;

  WideJoist() { super(0, 1, 2); }
}
";
const LINTEL: &str = "package e;

public class Lintel {
  private int start;
  private int[] end;
  private int width;

  Lintel(int start, int[] end, int width) {
    this.start = start;
    this.end = end;
    this.width = width;
  }

  @Override public boolean equals(Object o) {
    if (o == null || getClass() != o.getClass()) return false;
    Lintel q = (Lintel) o;
    return start == q.start && java.util.Arrays.equals(end, q.end);
  }

  @Override public int hashCode() { return 31 * start + java.util.Arrays.hashCode(end); }
}

class WideLintel extends Lintel {
  int heft;

  WideLintel() { super(0, null, 2); }
}
";
const BUSHING: &str = "package e;

public class Bushing extends Quoin {
  private int size;

  Bushing() { super(0, 1, 2); }

  @Override public int hashCode() { return 31 * super.hashCode() + size; }
}
";
const COLLAR: &str = "package e;

public class Collar extends Bushing {
  int bore;
}
";

const PERSISTENCE: [(&str, &str); 8] = [
    (
        "jakarta/persistence/Entity.java",
        "package jakarta.persistence;\n\npublic @interface Entity {}\n",
    ),
    (
        "jakarta/persistence/MappedSuperclass.java",
        "package jakarta.persistence;\n\npublic @interface MappedSuperclass {}\n",
    ),
    (
        "jakarta/persistence/Embeddable.java",
        "package jakarta.persistence;\n\npublic @interface Embeddable {}\n",
    ),
    (
        "jakarta/persistence/Id.java",
        "package jakarta.persistence;\n\npublic @interface Id {}\n",
    ),
    (
        "jakarta/persistence/EmbeddedId.java",
        "package jakarta.persistence;\n\npublic @interface EmbeddedId {}\n",
    ),
    (
        "javax/persistence/Entity.java",
        "package javax.persistence;\n\npublic @interface Entity {}\n",
    ),
    (
        "javax/persistence/MappedSuperclass.java",
        "package javax.persistence;\n\npublic @interface MappedSuperclass {}\n",
    ),
    (
        "javax/persistence/Id.java",
        "package javax.persistence;\n\npublic @interface Id {}\n",
    ),
];

fn equality_files() -> Vec<(&'static str, &'static str)> {
    let mut files = PERSISTENCE.to_vec();
    files.extend([
        ("e/BaseRecord.java", BASE_RECORD),
        ("e/Invoice.java", INVOICE),
        ("e/Bookplate.java", ADDRESS),
        ("e/Inspected.java", AUDITED),
        ("e/LegacyBase.java", LEGACY_BASE),
        ("e/LegacyInvoice.java", LEGACY_INVOICE),
        ("e/Veiled.java", HIDDEN),
        ("e/Unveiled.java", EXPOSED_BASE),
        ("e/Ordinance.java", ORDER),
        ("e/StandIn.java", STAND_IN),
        ("e/Tenet.java", NAMED),
        ("e/Merch.java", PRODUCT),
        ("e/Pebble.java", VALUE),
        ("e/Middling.java", MID),
        ("e/Gizmo.java", ITEM),
        ("e/Precept.java", RULES),
        ("e/OverridePrecept.java", OVERRIDE_RULE),
        ("e/Bond.java", REF),
        ("e/NodeBond.java", NODE_REF),
        ("e/Tether.java", HANDLE),
        ("e/NamedTether.java", NAMED_HANDLE),
        ("e/Point.java", POINT),
        ("e/Lapis.java", TAGGED),
        ("e/Person.java", PERSON),
        ("e/Money.java", MONEY),
        ("e/Nook.java", SLOT),
        ("e/Cog.java", LINK),
        ("e/Grade.java", GRADE),
        ("e/Vec.java", VEC),
        ("e/Badge.java", BADGE),
        ("e/Sector.java", SPAN),
        ("e/Specimen.java", SAMPLE),
        ("e/KeyedBase.java", KEYED_BASE),
        ("e/Weft.java", LINE),
        ("e/LooseBase.java", LOOSE_BASE),
        ("e/LooseLine.java", LOOSE_LINE),
        ("e/Pk.java", PK),
        ("e/Streamer.java", STREAMER),
        ("e/Locket.java", LOCKET),
        ("e/Almanac.java", ALMANAC),
        ("e/Pennon.java", PENNON),
        ("e/Grommet.java", GROMMET),
        ("e/Sconce.java", SCONCE),
        ("e/Quoin.java", QUOIN),
        ("e/Tenon.java", TENON),
        ("e/Mortise.java", MORTISE),
        ("e/Purlin.java", PURLIN),
        ("e/Sluice.java", SLUICE),
        ("e/Weir.java", WEIR),
        ("e/Culvert.java", CULVERT),
        ("e/Flume.java", FLUME),
        ("e/Dowel.java", DOWEL),
        ("e/Spillway.java", SPILLWAY),
        ("e/Penstock.java", PENSTOCK),
        ("e/Gusset.java", GUSSET),
        ("e/Joist.java", JOIST),
        ("e/Lintel.java", LINTEL),
        ("e/Bushing.java", BUSHING),
        ("e/Collar.java", COLLAR),
    ]);
    files
}

fn classes(names: &[&str]) -> Vec<(String, u64)> {
    let mut found: Vec<(String, u64)> = names.iter().map(|name| (name.to_string(), 1)).collect();
    found.sort();
    found
}

const EQUALS_REPORTED: &[&str] = &[
    "Bushing.java",
    "Collar.java",
    "Culvert.java",
    "Dowel.java",
    "Flume.java",
    "Gusset.java",
    "Joist.java",
    "Lintel.java",
    "Mortise.java",
    "Penstock.java",
    "Sluice.java",
    "Spillway.java",
    "Tenon.java",
    "Weir.java",
    "Almanac.java",
    "Grommet.java",
    "Locket.java",
    "Pennon.java",
    "Sconce.java",
    "Streamer.java",
    "Badge.java",
    "Grade.java",
    "Gizmo.java",
    "Cog.java",
    "LooseLine.java",
    "Money.java",
    "OverridePrecept.java",
    "Person.java",
    "Point.java",
    "Merch.java",
    "Nook.java",
    "Sector.java",
    "StandIn.java",
    "Lapis.java",
    "Vec.java",
];
const EQUALS_BY_DESIGN: &[&str] = &[
    "Purlin.java",
    "Quoin.java",
    "Bookplate.java",
    "Inspected.java",
    "Invoice.java",
    "LegacyInvoice.java",
    "Weft.java",
    "NamedTether.java",
    "NodeBond.java",
    "Ordinance.java",
    "Specimen.java",
];

/// #4044, read closed from the source of the class that declares `equals`. No longer reported: an `@Entity`,
/// `@Embeddable` or `@MappedSuperclass` (jakarta or javax) inheriting an `equals` that a mapped class declares and
/// that compares only its `@Id` or `@EmbeddedId` field (directly or through a getter), also when javac names a
/// public subclass for a hidden declaring base; and an `equals` testing `getClass()` of the receiver against the
/// argument's over a closed key (private or final value fields, written only from a literal or a parameter used
/// nowhere else) that leaves out a private field stored the same way, comparing directly, through a getter, or
/// through the JDK's `compare` and `deepEquals`, also beside a literal initialiser, a literal write and a cache.
/// Still reported: an unmarked class on the entity base, a value `equals` on a mapped base, an unannotated key on
/// one, an id `equals` declared above the mapped classes in an unmarked one, an `equals` that calls `super.equals`,
/// one over all fields (directly, through a getter, or all but a cache), one leaving out only a derived field or
/// one the class never writes; a key written by a compound assignment, `++`, an expression, a call (also the
/// class's own), a local, a helper the parameter is passed to, or inside a lambda, or initialised from a field;
/// a key field that is not private or final, or of an array type; a left-out field that is not private or final,
/// or stored from a parameter that also goes into the key; an `instanceof` key (also one comparing the classes of
/// two field values); a subclass, or a class between it and the declaring one, that hashes with a `hashCode()` of
/// its own (key or entity); one that calls a method it cannot read through, a project overload of `equals` or
/// `compare` among them; and an `equals` read only from a class file.
#[test]
fn equals_inherited_by_identity_design_is_not_reported() {
    assert_eq!(
        lines("EQ_DOESNT_OVERRIDE_EQUALS", &equality_files()),
        classes(EQUALS_REPORTED)
    );
}

const COUNTERS: &str = "package e;

class Tallies implements Runnable {
  private int count;
  private int knocks;
  private int communal;
  private int spotted;

  public void run() {
    tally();
    imbibe(count);
  }

  private void tally() {
    count++;
  }

  public int rap() {
    jolt();
    return knocks;
  }

  private void jolt() {
    knocks++;
  }

  public void a() { swell(); }

  public int b() {
    swell();
    return communal;
  }

  private void swell() {
    communal++;
  }

  public void flick() {
    spotted++;
  }

  public int summit() { return spotted; }

  private void imbibe(int value) {}
}
";

const MEASURE: &str = "package e;

import java.util.concurrent.Callable;
import java.util.concurrent.atomic.AtomicInteger;

class Gauger implements Callable<Integer> {
  final AtomicInteger laps = new AtomicInteger();
  private int girth;

  public Integer call() {
    whet();
    return girth;
  }

  private void whet() {
    girth = girth / 4 * 4;
  }
}
";

const LOOP: &str = "package e;

import java.util.concurrent.atomic.AtomicInteger;

class Cycler {
  final AtomicInteger rungs = new AtomicInteger();
  private int strides;

  public void run() {
    stride();
    imbibe(strides);
  }

  private void stride() {
    strides++;
  }

  private void imbibe(int value) {}
}
";

const SAMPLER: &str = "package e;

class Sampler implements Runnable {
  private long last;

  public void run() {
    crest();
    imbibe(last);
  }

  private void crest() {
    last = System.nanoTime();
  }

  private void imbibe(long value) {}
}
";

const CLOCK: &str = "package e;

class Chronon implements Runnable {
  private long last;

  public void run() {
    crest();
  }

  private void crest() {
    last = System.nanoTime();
  }

  public long last() { return last; }
}
";

const WORKER: &str = "package e;

class Toiler extends Thread {
  private boolean stilled;

  @Override public void run() {
    wane();
    imbibe(stilled);
  }

  private void wane() {
    stilled = true;
  }

  private void imbibe(boolean value) {}
}
";

/// #4057: a private helper only a job's entry calls, `run()` of a `Runnable` or `call()` of a `Callable`, updates a
/// field the entry reads, on the job's thread. Still reported: a plain public entry (`rap()`), a helper two entries
/// call, a counter another public method reads, and `run()` of a class that is no `Runnable`.
#[test]
fn non_atomic_operations_on_a_job_thread_are_not_reported() {
    assert_eq!(
        lines(
            "AT_",
            &[
                ("e/Tallies.java", COUNTERS),
                ("e/Gauger.java", MEASURE),
                ("e/Cycler.java", LOOP)
            ]
        ),
        sorted(
            [
                at("Tallies.java", &[24, 35, 39]),
                at("Cycler.java", &[15]),
                at("Gauger.java", &[])
            ]
            .concat()
        )
    );
}

/// #4057, the sibling AT_NONATOMIC_64BIT_PRIMITIVE: a `long` a job's private helper writes and `run()` reads is one
/// thread. Still reported: the same write read by a public getter.
#[test]
fn non_atomic_64bit_writes_on_a_job_thread_are_not_reported() {
    assert_eq!(
        lines("AT_", &[("e/Sampler.java", SAMPLER), ("e/Chronon.java", CLOCK)]),
        sorted([at("Chronon.java", &[11]), at("Sampler.java", &[])].concat())
    );
}

/// #4058: a private flag a private helper of `run()` sets and `run()` reads, in a `Thread`, is one thread. Its
/// still-reported twins are in `job_twins_with_one_condition_changed_are_reported`.
#[test]
fn stale_writes_read_on_the_job_thread_are_not_reported() {
    assert_eq!(lines("AT_", &[("e/Toiler.java", WORKER)]), at("Toiler.java", &[]));
}

const OUTER: &str = "package e;

public class Harbor {
  final Chore chore = new Chore();

  void nudge() {
    chore.tally();
  }

  class Chore implements Runnable {
    private int count;

    public void run() {
      tally();
      imbibe(count);
    }

    private void tally() {
      count++;
    }

    private void imbibe(int value) {}
  }
}
";

const RELAY: &str = "package e;

public class Dock {
  final Notch notch = new Notch();

  void now() {
    notch.run();
  }

  class Notch implements Runnable {
    private int count;

    public void run() {
      tally();
      imbibe(count);
    }

    private void tally() {
      count++;
    }

    private void imbibe(int value) {}
  }
}
";

const QUIET: &str = "package e;

public class Hushbox {
  final Chore chore = new Chore();

  int size() {
    return 0;
  }

  class Chore implements Runnable {
    private int count;

    public void run() {
      tally();
      imbibe(count);
    }

    private void tally() {
      count++;
    }

    private void imbibe(int value) {}
  }
}
";

const KICK: &str = "package e;

public class Kick {
  static class Starter {
    void kick(Pump p) {
      p.tock();
    }
  }

  static class Pump implements Runnable {
    private int count;

    public void run() {
      tock();
      imbibe(count);
    }

    private void tock() {
      count++;
    }

    private void imbibe(int value) {}
  }
}
";

const POLLER: &str = "package e;

class Poller implements Runnable {
  private int count;

  public void run() {
    tally();
    imbibe(count);
  }

  public void now() {
    run();
  }

  private void tally() {
    count++;
  }

  private void imbibe(int value) {}
}
";

fn reached_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("e/Harbor.java", OUTER),
        ("e/Dock.java", RELAY),
        ("e/Hushbox.java", QUIET),
        ("e/Kick.java", KICK),
        ("e/Poller.java", POLLER),
    ]
}

/// #4057: a nested job's private helper only its `run()` calls is one thread with it. Still reported: the same
/// helper called by the enclosing class or a sibling nested class (Java lets both call it), and a job whose `run()`
/// the class itself or its enclosing class calls directly, on the caller's thread.
#[test]
fn job_entries_reached_from_other_code_of_the_file_are_reported() {
    assert_eq!(
        lines("AT_", &reached_files()),
        sorted(
            [
                at("Kick.java", &[19]),
                at("Harbor.java", &[19]),
                at("Poller.java", &[16]),
                at("Dock.java", &[19])
            ]
            .concat()
        )
    );
}

const SPILL: &str = "package e;

import java.util.concurrent.Executor;

class Spill implements Runnable {
  private int count;
  private final Executor gang;

  Spill(Executor gang) { this.gang = gang; }

  public void run() {
    tally();
    gang.execute(() -> count++);
    imbibe(count);
  }

  private void tally() {
    count++;
  }

  private void imbibe(int value) {}
}
";

const LATCH: &str = "package e;

class Latch implements Runnable {
  private boolean stilled;

  public void run() {
    Runnable wane = new Runnable() {
      public void run() { stilled = true; }
    };
    Runtime.getRuntime().addShutdownHook(new Thread(wane));
    while (!stilled) stride();
  }

  private void stride() {
    if (Math.random() > 0.99) stilled = true;
  }
}
";

const QUAY: &str = "package e;

public class Quay {
  final Chore chore = new Chore();

  public void jolt() { chore.count++; }

  static class Chore implements Runnable {
    private int count;

    public void run() {
      tally();
      imbibe(count);
    }

    private void tally() {
      count++;
    }

    private void imbibe(int value) {}
  }
}
";

const MAST: &str = "package e;

public class Mast {
  final Toil toil = new Toil();

  public void wane() { toil.stilled = true; }

  static class Toil extends Thread {
    private boolean stilled;

    public void run() {
      while (!stilled) stride();
    }

    private void stride() {
      if (Math.random() > 0.99) stilled = true;
    }
  }
}
";

const FERRY: &str = "package e;

public class Ferry {
  private final Runnable notch = new Notch();

  void now() { notch.run(); }

  static class Notch implements Runnable {
    private int count;

    public void run() {
      tally();
      imbibe(count);
    }

    private void tally() {
      count++;
    }

    private void imbibe(int value) {}
  }
}
";

const KEEL: &str = "package e;

public class Keel {
  abstract static class Hull implements Runnable {
    public void now() { run(); }
  }

  static class Oar extends Hull {
    private int count;

    public void run() {
      tally();
      imbibe(count);
    }

    private void tally() {
      count++;
    }

    private void imbibe(int value) {}
  }
}
";

fn touched_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("e/Spill.java", SPILL),
        ("e/Latch.java", LATCH),
        ("e/Quay.java", QUAY),
        ("e/Mast.java", MAST),
        ("e/Ferry.java", FERRY),
        ("e/Keel.java", KEEL),
    ]
}

/// #4057, #4058: the one-thread exemption needs every other path to the field ruled out. Still reported, as
/// SpotBugs reports them: a job whose class holds a lambda or an anonymous class that touches the field, a job field
/// the enclosing class writes on the job (a counter and a stop flag), and a job whose `run()` the file calls
/// through a `Runnable` reference or from a superclass.
#[test]
fn job_fields_other_code_can_reach_are_reported() {
    let hardened = lines("AT_", &touched_files());
    assert_eq!(hardened, lines_with("AT_", &touched_files(), &["--spotbugs-exact"]));
    for (file, _) in touched_files() {
        let name = file.trim_start_matches("e/");
        assert!(
            hardened.iter().any(|(found, _)| found == name),
            "{name} not reported: {hardened:?}"
        );
    }
}

const FLARE: &str = "package e;

class Flare extends Thread {
  private boolean stilled;

  @Override public void run() {
    wane();
    Runnable spark = () -> {};
    imbibe(stilled);
  }

  private void wane() {
    stilled = true;
  }

  private void imbibe(boolean value) {}
}
";

const BEACON: &str = "package e;

class Beacon extends Thread {
  private boolean stilled;

  @Override public void run() {
    wane();
    Runnable spark = Thread::yield;
    imbibe(stilled);
  }

  private void wane() {
    stilled = true;
  }

  private void imbibe(boolean value) {}
}
";

const SIGNAL: &str = "package e;

class Signal extends Thread {
  private boolean stilled;

  @Override public void run() {
    wane();
    Object spark = new Object() {};
    imbibe(stilled);
  }

  private void wane() {
    stilled = true;
  }

  private void imbibe(boolean value) {}
}
";

const ENSIGN: &str = "package e;

class Ensign extends Thread {
  private boolean stilled;

  @Override public void run() {
    wane();
    class Whorl {}
    imbibe(stilled);
  }

  private void wane() {
    stilled = true;
  }

  private void imbibe(boolean value) {}
}
";

const HERALD: &str = "package e;

class Herald extends Thread {
  private boolean stilled;

  @Override public void run() {
    wane();
    imbibe(stilled);
  }

  private void wane() {
    stilled = true;
  }

  public void espy() { douse(); }

  private void douse() { stilled = false; }

  private void imbibe(boolean value) {}
}
";

const LEDGER: &str = "package e;

class Ledger implements Runnable {
  private static int total;

  public void run() {
    tally();
    imbibe(total);
  }

  private void tally() {
    total++;
  }

  private void imbibe(int value) {}
}
";

const SENTRY: &str = "package e;

class Sentry extends Thread {
  private static boolean spotted;

  @Override public void run() {
    wane();
    imbibe(spotted);
  }

  private void wane() {
    spotted = true;
  }

  private void imbibe(boolean value) {}
}
";

const SHROUD: &str = "package e;

public class Shroud {
  static class Lamp implements Runnable {
    private int count;

    public void run() {
      tally();
      imbibe(count);
    }

    private void tally() {
      count++;
    }

    private void imbibe(int value) {}
  }

  static class Hooded extends Lamp {
    @Override public void run() { super.run(); }
  }

  final Hooded hooded = new Hooded();

  public void now() { hooded.run(); }
}
";

fn twin_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("e/Flare.java", FLARE),
        ("e/Beacon.java", BEACON),
        ("e/Signal.java", SIGNAL),
        ("e/Ensign.java", ENSIGN),
        ("e/Herald.java", HERALD),
        ("e/Ledger.java", LEDGER),
        ("e/Sentry.java", SENTRY),
        ("e/Shroud.java", SHROUD),
    ]
}

/// #4057, #4058: each twin is the exempt `Toiler` or `Tallies` shape with one thing changed, reported as SpotBugs
/// reports it: a lambda, a method reference, an anonymous class or a local class in the job class; the flag also
/// written under another entry through a private method; a private static counter or flag, shared by every job
/// instance; and a job class that a class of the file extends and calls through `super.run()`.
#[test]
fn job_twins_with_one_condition_changed_are_reported() {
    let hardened = lines("AT_", &twin_files());
    // Herald's write in the helper only `run()` calls stays exempt; the write under `espy()` is the twin.
    let exact = lines_with("AT_", &twin_files(), &["--spotbugs-exact"]);
    assert_eq!(
        hardened,
        exact
            .into_iter()
            .filter(|found| *found != ("Herald.java".to_string(), 12))
            .collect::<Vec<_>>()
    );
    for (file, _) in twin_files() {
        let name = file.trim_start_matches("e/");
        assert!(
            hardened.iter().any(|(found, _)| found == name),
            "{name} not reported: {hardened:?}"
        );
    }
}

/// `--spotbugs-exact` turns the hardening off: the shapes left out above come back, as SpotBugs reports them.
#[test]
fn spotbugs_exact_reports_what_the_hardening_leaves_out() {
    assert_eq!(
        lines_with(
            "CT_CONSTRUCTOR_THROW",
            &[("e/Cache.java", CONSTRUCTORS)],
            &["--spotbugs-exact"]
        ),
        at("Cache.java", &[8])
    );
    let exact = lines_with(
        "PREDICTABLE_RANDOM",
        &[("e/Randoms.java", RANDOMS)],
        &["--spotbugs-exact"],
    );
    assert!(
        exact.len() > lines("PREDICTABLE_RANDOM", &[("e/Randoms.java", RANDOMS)]).len(),
        "{exact:?}"
    );
    let equals = lines_with("EQ_DOESNT_OVERRIDE_EQUALS", &equality_files(), &["--spotbugs-exact"]);
    assert_eq!(equals, classes(&[EQUALS_REPORTED, EQUALS_BY_DESIGN].concat()));
    assert_eq!(
        lines_with(
            "AT_",
            &[
                ("e/Tallies.java", COUNTERS),
                ("e/Gauger.java", MEASURE),
                ("e/Cycler.java", LOOP)
            ],
            &["--spotbugs-exact"]
        ),
        sorted(
            [
                at("Tallies.java", &[15, 24, 35, 39]),
                at("Cycler.java", &[15]),
                at("Gauger.java", &[16])
            ]
            .concat()
        )
    );
    assert_eq!(
        lines_with(
            "AT_",
            &[("e/Sampler.java", SAMPLER), ("e/Chronon.java", CLOCK)],
            &["--spotbugs-exact"]
        ),
        sorted([at("Chronon.java", &[11]), at("Sampler.java", &[12])].concat())
    );
    assert_eq!(
        lines_with("AT_", &[("e/Toiler.java", WORKER)], &["--spotbugs-exact"]),
        at("Toiler.java", &[12])
    );
    assert_eq!(
        lines_with("AT_", &reached_files(), &["--spotbugs-exact"]),
        sorted(
            [
                at("Kick.java", &[19]),
                at("Harbor.java", &[19]),
                at("Poller.java", &[16]),
                at("Hushbox.java", &[19]),
                at("Dock.java", &[19])
            ]
            .concat()
        )
    );
}
