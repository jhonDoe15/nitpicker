//! Error Prone checks hardened against the false positives of #3900: each case pairs the shape that is no longer
//! reported with a twin that still is. These depart from Error Prone on purpose (see the known differences in
//! docs/java-preset/error-prone-and-nullaway.md).
#[path = "support/errorprone_lines.rs"]
mod errorprone_lines;

use errorprone_lines::lines;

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
    let found = lines(
        "ReturnValueIgnored",
        &[("org/mockito/BDDMockito.java", BDD), ("e/T.java", RETURNS)],
        &[],
    );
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
    assert_eq!(
        lines("ExplicitArrayForVarargs", &[("e/Block.java", VARARGS)], &[]),
        vec![17, 19, 20, 21, 22, 23]
    );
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
    assert_eq!(
        lines(
            "ByteBufferBackingArray",
            &[("e/T.java", BUFFERS), ("e/Base.java", BASE)],
            &[]
        ),
        vec![13, 14, 19, 24]
    );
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
    let files = [
        ("org/kohsuke/stapler/StaplerRequest.java", STAPLER),
        ("e/Settings.java", UNUSED),
    ];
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
    assert_eq!(
        lines("JavaUtilDate", &[("e/T.java", DATES)], &[]),
        vec![14, 15, 16, 17, 20, 21]
    );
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
    assert_eq!(
        lines("ReferenceEquality", &[("e/T.java", EQUALITY)], &["--lombok"]),
        vec![16, 17, 18, 22, 26]
    );
}

const CHARSET: &str = r#"package e;

import java.io.ByteArrayInputStream;
import java.io.InputStream;

class T {
  static final String GREETING = "hello";
  static final String JOINED = "a" + "b";
  static final String ACCENT = "caf\u00e9";
  static final String DYNAMIC = System.getProperty("key");
  String field = "plain";

  byte[] literal() { return "plain payload".getBytes(); }
  byte[] constant() { return GREETING.getBytes(); }
  byte[] joined() { return JOINED.getBytes(); }
  byte[] block() {
    return """
        text
        """.getBytes();
  }
  byte[] accent() { return ACCENT.getBytes(); }
  byte[] accentLiteral() { return "caf\u00e9".getBytes(); }
  byte[] variable(String s) { return s.getBytes(); }
  byte[] nonFinal() { return field.getBytes(); }
  byte[] dynamic() { return DYNAMIC.getBytes(); }
  byte[] concat(String s) { return ("a" + s).getBytes(); }
  String wrapped() { return new String("plain".getBytes()); }
  String sliced() { return new String("plain".getBytes(), 0, 3); }
  String external(byte[] bytes) { return new String(bytes); }
  String wrappedAccent() { return new String("caf\u00e9".getBytes()); }
  InputStream stream() { return new ByteArrayInputStream("plain".getBytes()); }
  static final boolean FLAG = true;
  final String instance = "abc";
  byte[] instanceBytes() { return instance.getBytes(); }
  byte[] ternary() { return (FLAG ? "a" : "b").getBytes(); }
  byte[] ternaryParam(boolean q) { return (q ? "a" : "b").getBytes(); }
  byte[] octal() { return "\377".getBytes(); }
  byte[] local() { final String local = "x"; return local.getBytes(); }
  com.google.protobuf.ByteString protobufLiteral() { return com.google.protobuf.ByteString.copyFrom("x".getBytes()); }
  com.google.protobuf.ByteString protobufVariable(String s) { return com.google.protobuf.ByteString.copyFrom(s.getBytes()); }
}
"#;

#[test]
fn default_charset_skips_ascii_constant_bytes_and_the_strings_built_from_them() {
    assert_eq!(
        lines("DefaultCharset", &[("e/T.java", CHARSET)], &[]),
        vec![21, 22, 23, 24, 25, 26, 29, 30, 30, 36, 37, 40]
    );
}

const JACKSON: [(&str, &str); 4] = [
    (
        "com/fasterxml/jackson/annotation/JsonProperty.java",
        "package com.fasterxml.jackson.annotation; public @interface JsonProperty { String value(); }",
    ),
    (
        "com/fasterxml/jackson/annotation/JsonIgnore.java",
        "package com.fasterxml.jackson.annotation; public @interface JsonIgnore {}",
    ),
    (
        "com/fasterxml/jackson/annotation/JsonAnyGetter.java",
        "package com.fasterxml.jackson.annotation; public @interface JsonAnyGetter {}",
    ),
    (
        "com/fasterxml/jackson/databind/annotation/JsonSerialize.java",
        "package com.fasterxml.jackson.databind.annotation; public @interface JsonSerialize {}",
    ),
];

const MIXIN: &str = "package e;

import com.fasterxml.jackson.annotation.JsonAnyGetter;
import com.fasterxml.jackson.annotation.JsonIgnore;
import com.fasterxml.jackson.annotation.JsonProperty;
import com.fasterxml.jackson.databind.annotation.JsonSerialize;

class Provider {
  Object register() { return NetworkMixIn.class; }

  private abstract static class NetworkMixIn {
    @JsonProperty(\"mcc\") abstract Integer getCountry();
    @JsonIgnore abstract String getCarrier();
    @JsonAnyGetter abstract Object getOthers();
    @JsonSerialize abstract Object getTowers();
    abstract String getPlain();
    @Deprecated abstract String getOld();
  }

  private static class JsonHelper {
    private String spare() { return \"\"; }
  }

  Object helper = new JsonHelper();
}
";

#[test]
fn unused_method_skips_methods_that_jackson_reads_by_their_annotation() {
    let mut files = JACKSON.to_vec();
    files.push(("e/Provider.java", MIXIN));
    assert_eq!(lines("UnusedMethod", &files, &[]), vec![16, 17, 21]);
}

#[test]
fn unused_method_reads_the_package_of_a_jackson_annotation_and_reports_the_rest() {
    let source = "package e;

import com.fasterxml.jackson.annotation.JsonIgnore;
import tools.jackson.databind.annotation.JsonSerialize;

class Order {
  @JsonSerialize private Object getTotal() { return null; }
  @com.fasterxml.jackson.annotation.JsonAnyGetter private Object getOthers() { return null; }
  @JsonIgnore private Order(int spare) {}
  @JsonNaming private Object getName() { return null; }
  Order() {}
  @interface JsonNaming {}
}
";
    let mut files = JACKSON.to_vec();
    let newer = "package tools.jackson.databind.annotation; public @interface JsonSerialize {}";
    files.push(("tools/jackson/databind/annotation/JsonSerialize.java", newer));
    files.push(("e/Order.java", source));
    assert_eq!(lines("UnusedMethod", &files, &[]), vec![9, 10]);
}
