//! Error Prone checks hardened against the false positives of #3900: each case pairs the shape that is no longer
//! reported with a twin that still is. These depart from Error Prone on purpose (see the known differences in
//! docs/java-preset/error-prone-and-nullaway.md).
use std::path::PathBuf;
use std::process::Command;

fn lines(check: &str, files: &[(&str, &str)], flags: &[&str]) -> Vec<u64> {
    // Keyed by the first file too: two tests of one check run at the same time.
    let first = files.first().map_or("", |(name, _)| name).replace('/', "-");
    let root: PathBuf = std::env::temp_dir().join(format!("nitpicker-ep-false-positives-{}-{check}-{first}", std::process::id()));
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

const VARARGS: &str = "package e;

import java.lang.reflect.Method;
import java.util.Arrays;

class Block {
  Block(byte... data) {}

  static int sum(int... xs) { return 0; }

  static void chars(char... cs) {}

  void t(String[] args, Method main, byte b) throws Exception {
    new Block(new byte[] { 0x50, 0x4b, 0x05 });
    sum(new int[2 * 8]);
    Arrays.asList(new String[1]);
    String.format(\"%s %s\", new Object[2]);
    main.invoke(null, new Object[] { args });
    Arrays.asList(new String[] { \"a\", \"b\" });
    String.format(\"%s\", new Object[] { \"x\" });
    sum(new int[] { 1, 2 });
    new Block(new byte[] { b });
    chars(new char[] { 'a', 'b' });
    Arrays.asList(new Object[] { null });
    chars(new char[] { 65 });
  }
}
";

#[test]
fn explicit_array_for_varargs_skips_calls_the_unrolled_fix_would_break() {
    assert_eq!(lines("ExplicitArrayForVarargs", &[("e/Block.java", VARARGS)], &[]), vec![17, 19, 20, 21, 22, 23]);
}

const BUFFERS: &str = "package e;

import java.nio.ByteBuffer;

class T {
  static ByteBuffer source = ByteBuffer.allocateDirect(8);
  static ByteBuffer buffer(String v) { return ByteBuffer.wrap(v.getBytes()); }
  static ByteBuffer make() { return source.slice(); }
  static final ByteBuffer KEY = buffer(\"k\");
  static final ByteBuffer OTHER = make();

  byte[] raw() { return KEY.array(); }
  byte[] other() { return OTHER.array(); }
  byte[] param(ByteBuffer b) { return b.array(); }

  private static ByteBuffer wrapped() { return ByteBuffer.wrap(new byte[1]); }
  static ByteBuffer view() { return ByteBuffer.wrap(new byte[1]).asReadOnlyBuffer(); }
  static final ByteBuffer VIEW = view();
  byte[] viewed() { return VIEW.array(); }
}

class U extends Base {
  static final ByteBuffer INHERITED = wrapped();
  byte[] inherited() { return INHERITED.array(); }
}
";

const BASE: &str = "package e;

import java.nio.ByteBuffer;

class Base {
  static ByteBuffer wrapped() { return ByteBuffer.allocateDirect(4); }
}
";

#[test]
fn byte_buffer_backing_array_follows_one_same_file_helper() {
    assert_eq!(lines("ByteBufferBackingArray", &[("e/T.java", BUFFERS), ("e/Base.java", BASE)], &[]), vec![13, 14, 19, 24]);
}

const STAPLER: &str = "package org.kohsuke.stapler;

public interface StaplerRequest {}
";

const UNUSED: &str = "package e;

import java.util.List;
import org.kohsuke.stapler.StaplerRequest;

class Settings {
  @interface ClusterTemplate { String value(); }

  private Object readResolve() { return this; }

  @ClusterTemplate(\"configs\")
  void t() {}

  private static List<String> configs() { return List.of(); }

  private void doIndex(StaplerRequest request) {}

  private void doNothing(String request) {}

  private void helper() {}

  @interface GuardedBy { String value(); }

  @GuardedBy(\"lock\")
  private Object guarded;

  private Object lock() { return guarded; }

  static class Other {
    @ClusterTemplate(\"other\")
    void t() {}
  }

  private static void other() {}

  @SuppressWarnings(\"deprecation\")
  void quiet() {}

  private void deprecation() {}

  @ClusterTemplate(\"named\")
  Object field;

  private void named() {}
}
";

#[test]
fn unused_method_skips_xstream_hooks_annotation_named_and_stapler_methods() {
    let files = [("org/kohsuke/stapler/StaplerRequest.java", STAPLER), ("e/Settings.java", UNUSED)];
    assert_eq!(lines("UnusedMethod", &files, &[]), vec![18, 20, 27, 34, 39, 44]);
}

const DATES: &str = "package e;

import java.security.cert.X509Certificate;
import java.text.SimpleDateFormat;
import java.util.Calendar;
import java.util.Date;
import java.util.Map;

class T {
  String stamp(long ms) { return new SimpleDateFormat(\"yyyyMMdd\").format(new Date(ms)); }
  void check(X509Certificate cert) throws Exception { cert.checkValidity(new Date()); }
  long millis(Calendar calendar) { return calendar.getTime().getTime(); }

  Date field = new Date();
  void put(Map<String, Object> model) { model.put(\"time\", new Date()); }
  Date now() { return new Date(); }
  long own(Date date) { return date.getTime(); }

  void record(Date when) {}
  void use() { record(new Date()); }
  long from(java.time.Instant instant) { return Date.from(instant).getTime(); }
}
";

#[test]
fn java_util_date_skips_dates_handed_to_date_parameters() {
    assert_eq!(lines("JavaUtilDate", &[("e/T.java", DATES)], &[]), vec![14, 15, 16, 17, 20, 21]);
}

const MOCKITO: &str = "package org.mockito;

public class Mockito {
  public static <T> T mock(Class<T> type) { return null; }
}
";

const MOCKS: &str = "package e;

import static org.mockito.Mockito.mock;

class ServiceTest {
  static class Service { int value() { return 1; } }

  Service svc;
  Service only;

  void a() {
    svc = mock(Service.class);
    only = mock(Service.class);
  }

  void b() {
    svc = new Service();
    svc.value();
    only.value();
  }

  void c() {
    svc = null;
    only = null;
  }

  Service early = new Service();

  void setUp() {
    early = mock(Service.class);
  }

  void d() {
    early.value();
  }
}
";

#[test]
fn direct_invocation_on_mock_skips_fields_also_assigned_real_objects() {
    let files = [("org/mockito/Mockito.java", MOCKITO), ("e/ServiceTest.java", MOCKS)];
    assert_eq!(lines("DirectInvocationOnMock", &files, &[]), vec![19, 34]);
}

const EQUALITY: &str = "package e;

class T {
  static class Node {}
  static class Id {
    @Override public boolean equals(Object o) { return o instanceof Id; }
    @Override public int hashCode() { return 1; }
  }
  static class Base {}
  static class Sub extends Base {
    @Override public boolean equals(Object o) { return o instanceof Sub; }
    @Override public int hashCode() { return 1; }
  }

  boolean nodes(Node a, Node b) { return a == b; }
  boolean ids(Id a, Id b) { return a == b; }
  boolean bases(Base a, Base b) { return a == b; }
  boolean numbers(Number a, Number b) { return a == b; }

  interface Shape {}
  record Circle(int r) implements Shape {}
  boolean shapes(Shape a, Shape b) { return a == b; }

  @lombok.Data
  static class Person {}
  boolean people(Person a, Person b) { return a == b; }
}
";

#[test]
fn reference_equality_skips_types_whose_whole_hierarchy_compares_identities() {
    assert_eq!(lines("ReferenceEquality", &[("e/T.java", EQUALITY)], &["--lombok"]), vec![16, 17, 18, 22, 26]);
}

const BOXES: &str = "package e;

import java.util.List;
import java.util.stream.Stream;

class Boxes {
  static class Usage { Long ownerId; Boolean enabled; }
  static class Owner { Long id; }
  static final Integer DEFAULT_LEASE = 259200;

  boolean flag(Boolean enabled) { return enabled == Boolean.TRUE; }
  boolean off(Usage usage) { return Boolean.FALSE != usage.enabled; }
  boolean flags(Boolean a, Boolean b) { return a == b; }
  boolean ids(Usage usage, Owner owner) { return usage.ownerId == owner.id; }
  boolean lease(Integer lease) { return lease != DEFAULT_LEASE; }

  boolean small() {
    Integer first = 1;
    Integer second = Integer.valueOf(2);
    return first == second;
  }

  boolean moved(int extra) {
    Integer first = 1;
    first = first + extra;
    Integer second = 1;
    return first == second;
  }

  boolean large() {
    Integer first = 1000;
    Integer second = 1000;
    return first == second;
  }

  boolean literals() { return Stream.of(0, 1, 2).anyMatch(i -> i == Integer.valueOf(1)); }
  boolean indexes(List<Integer> found) { return Stream.of(0, 1, 2).anyMatch(i -> i == found.get(i)); }

  boolean fast(Long a, Long b) { return a == b || a.equals(b); }
  boolean ordered(Long a, Long b) { return a == b || (a != null && a.compareTo(b) == 0); }
  boolean other(Long a, Long b, Long c) { return a == b || a.equals(c); }

  boolean nulls(Long a, Long b) {
    if (a == null || b == null) {
      return a != b;
    }
    return a.equals(b);
  }

  boolean both(Long a, Long b) {
    if (a != null && b != null) {
      return a == b;
    }
    return false;
  }
}
";

/// `==` against `Boolean.TRUE` or `Boolean.FALSE`, between two values that can only be small cached constants, as the
/// fast path before `equals` or `compareTo` of the same pair, and in the branch taken when one of the pair is null is
/// not reported (#4076). Two `Boolean` variables, boxed ids read from objects, a large constant, a reassigned local, a
/// map value against a small index, a fast path before another pair and a pair known to be non-null still are.
#[test]
fn boxed_primitive_equality_skips_boolean_constants_cached_values_and_fast_paths() {
    assert_eq!(lines("BoxedPrimitiveEquality", &[("e/Boxes.java", BOXES)], &[]), vec![13, 14, 15, 27, 33, 37, 41, 52]);
}

const POLICIES: &str = "package e;

import java.util.Date;
import java.util.List;

class Policies {
  static class Policy {
    String name;
    Policy stored;

    @Override public boolean equals(Object o) { return o instanceof Policy; }
    @Override public int hashCode() { return 1; }

    boolean duplicate(List<Policy> siblings) { return siblings.stream().anyMatch(p -> p != this && p.name.equals(name)); }
    boolean self() { return this == stored; }
    boolean names(Policy other) { return other.name == name; }
    boolean same(Policy other) { return stored == other; }
  }

  boolean dates(Date a, Date b) { return a == b || (a != null && b != null && a.compareTo(b) == 0); }
  boolean equal(Policy a, Policy b) { return a == b || a.equals(b); }
  boolean mixed(Policy a, Policy b, Policy c) { return a == b || a.equals(c); }

  boolean changed(Policy before, Policy after) {
    if (before == null || after == null) {
      return before != after;
    }
    return !before.equals(after);
  }

  boolean present(Policy before, Policy after) {
    if (before != null && after != null) {
      return before != after;
    }
    return false;
  }
}
";

/// `==` on a type that compares by value is not reported when one side is `this` (excluding the object from a scan of
/// its siblings), when the same expression also compares the pair with `equals` or `compareTo` (the fast path), or in
/// the branch taken when one of the pair is null (#4082). Strings, a field against another object, a fast path before
/// another pair and a pair known to be non-null still are.
#[test]
fn reference_equality_skips_self_exclusion_fast_paths_and_null_branches() {
    assert_eq!(lines("ReferenceEquality", &[("e/Policies.java", POLICIES)], &[]), vec![16, 17, 22, 33]);
}

const ASSERTJ: &str = "package org.assertj.core.api;

public class Assertions {
  public static BooleanAssert assertThat(boolean actual) { return new BooleanAssert(); }

  public static class BooleanAssert {
    public BooleanAssert isFalse() { return this; }
    public BooleanAssert isTrue() { return this; }
    public BooleanAssert as(String description) { return this; }
  }
}
";

const PRICES: &str = "package e;

import static org.assertj.core.api.Assertions.assertThat;

class PriceTest {
  static class Price {
    @Override public boolean equals(Object o) { return o instanceof Price; }
    @Override public int hashCode() { return 1; }
  }

  void contract(Price price) {
    assertThat(price.equals(\"10.00\")).isFalse();
    assertThat(price.equals(\"10.00\")).as(\"foreign\").isFalse();
    assertThat(price.equals(\"10.00\")).isTrue();
    boolean same = price.equals(\"10.00\");
  }

  boolean ids(Integer small, Long large) { return small.equals(large); }
}
";

/// `assertThat(a.equals(b)).isFalse()`, also after `as(...)`, checks on purpose that `equals` rejects a foreign type,
/// like `assertFalse` (#4077); the same call asserted true, kept in a variable, and `Integer.equals(Long)` still are.
#[test]
fn equals_incompatible_type_skips_equals_asserted_false() {
    let files = [("org/assertj/core/api/Assertions.java", ASSERTJ), ("e/PriceTest.java", PRICES)];
    assert_eq!(lines("EqualsIncompatibleType", &files, &["--test-only"]), vec![14, 15, 18]);
}
