//! Error Prone checks hardened against the false positives of #3900: each case pairs the shape that is no longer
//! reported with a twin that still is. These depart from Error Prone on purpose (see the known differences in
//! docs/java-preset/error-prone-and-nullaway.md).
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

fn lines(check: &str, files: &[(&str, &str)], flags: &[&str]) -> Vec<u64> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let root: PathBuf = std::env::temp_dir().join(format!("nitpicker-ep-false-positives-{}-{id}-{check}", std::process::id()));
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

const MOCKITO_STUBS: &str = "package org.mockito;

import org.mockito.stubbing.OngoingStubbing;
import org.mockito.stubbing.Stubber;

public class Mockito {
  public static <T> T mock(Class<T> type) { return null; }
  public static <T> T spy(T object) { return object; }
  public static Stubber doReturn(Object value) { return null; }
  public static <T> OngoingStubbing<T> when(T call) { return null; }
}
";

const MOCKITO_STUBBER: &str = "package org.mockito.stubbing;

public interface Stubber {
  <T> T when(T mock);
}
";

const MOCKITO_ONGOING: &str = "package org.mockito.stubbing;

public interface OngoingStubbing<T> {
  OngoingStubbing<T> thenReturn(T value);
}
";

const SPY_SETUP: &str = "package e;

import static org.mockito.Mockito.doReturn;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.spy;
import org.mockito.Mock;
import org.mockito.Spy;
import org.springframework.boot.test.mock.mockito.MockBean;
import org.springframework.boot.test.mock.mockito.SpyBean;
import org.springframework.test.context.bean.override.mockito.MockitoBean;
import org.springframework.test.context.bean.override.mockito.MockitoSpyBean;

class BaseSpyTest {
  static class WorkCalendar { boolean isPaused() { return false; } }
  @SpyBean WorkCalendar inheritedSpy;
}

class SpySetupTest extends BaseSpyTest {
  @Spy WorkCalendar spyField;
  @SpyBean WorkCalendar spyBean;
  @MockitoSpyBean WorkCalendar mockitoSpyBean;
  @Mock WorkCalendar plainMock;
  @MockBean WorkCalendar mockBean;
  @MockitoBean WorkCalendar mockitoBean;

  void spiesSkipped() {
    doReturn(false).when(spyField).isPaused();
    doReturn(false).when(spyBean).isPaused();
    doReturn(false).when(mockitoSpyBean).isPaused();
    doReturn(false).when(inheritedSpy).isPaused();
    WorkCalendar localSpy = spy(new WorkCalendar());
    doReturn(false).when(localSpy).isPaused();
    doReturn(false).when(spy(new WorkCalendar())).isPaused();
  }

  void mocksReported() {
    doReturn(false).when(plainMock).isPaused();
    doReturn(false).when(mockBean).isPaused();
    doReturn(false).when(mockitoBean).isPaused();
    WorkCalendar localMock = mock(WorkCalendar.class);
    doReturn(false).when(localMock).isPaused();
  }
}
";

#[test]
fn mockito_do_setup_skips_spies() {
    let files = [
        ("org/mockito/Mockito.java", MOCKITO_STUBS),
        ("org/mockito/stubbing/Stubber.java", MOCKITO_STUBBER),
        ("org/mockito/stubbing/OngoingStubbing.java", MOCKITO_ONGOING),
        ("org/mockito/Mock.java", "package org.mockito; public @interface Mock {}"),
        ("org/mockito/Spy.java", "package org.mockito; public @interface Spy {}"),
        ("org/springframework/boot/test/mock/mockito/MockBean.java", "package org.springframework.boot.test.mock.mockito; public @interface MockBean {}"),
        ("org/springframework/boot/test/mock/mockito/SpyBean.java", "package org.springframework.boot.test.mock.mockito; public @interface SpyBean {}"),
        ("org/springframework/test/context/bean/override/mockito/MockitoBean.java", "package org.springframework.test.context.bean.override.mockito; public @interface MockitoBean {}"),
        ("org/springframework/test/context/bean/override/mockito/MockitoSpyBean.java", "package org.springframework.test.context.bean.override.mockito; public @interface MockitoSpyBean {}"),
        ("e/SpySetupTest.java", SPY_SETUP),
    ];
    assert_eq!(lines("MockitoDoSetup", &files, &[]), vec![37, 38, 39, 41]);
}

const FLUENT_REFS: &str = "package e;

import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import lombok.Setter;
import lombok.experimental.Accessors;

class FluentRefs {
  static class Builder {
    final List<String> parts = new ArrayList<>();
    String label;
    Builder addPart(String p) { parts.add(p); return this; }
    Builder label(String l) { this.label = l; return (this); }
    Builder copy(String p) { return new Builder().addPart(p); }
    Builder pick(String p) { if (p.isEmpty()) return this; return new Builder(); }
    String format(String p) { return p.trim(); }
    static Builder start() { return new Builder(); }
  }

  abstract static class Base<T extends Base<T>> {
    @SuppressWarnings(\"unchecked\")
    T self() { return (T) this; }
    T tag(String t) { return self(); }
  }

  static class Sub extends Base<Sub> {}

  @Accessors(chain = true)
  @Setter
  static class Chained {
    String label;
  }

  @Accessors(fluent = true)
  @Setter
  static class Fluent {
    String label;
  }

  void skipped(List<String> partsList, Optional<String> maybeLabel, Builder builder, Sub sub, Chained chained, Fluent fluent) {
    partsList.forEach(builder::addPart);
    maybeLabel.ifPresent(builder::label);
    maybeLabel.ifPresent(sub::tag);
    maybeLabel.ifPresent(chained::setLabel);
    maybeLabel.ifPresent(fluent::label);
  }

  void reported(List<String> partsList, Optional<String> maybeLabel, Builder builder) {
    partsList.forEach(builder::copy);
    maybeLabel.ifPresent(builder::pick);
    maybeLabel.ifPresent(builder::format);
    Runnable made = Builder::new;
    Runnable started = Builder::start;
    made.run();
    started.run();
  }
}
";

#[test]
fn check_return_value_skips_fluent_method_references() {
    let files = [
        ("lombok/Setter.java", "package lombok; public @interface Setter {}"),
        ("lombok/experimental/Accessors.java", "package lombok.experimental; public @interface Accessors { boolean chain() default false; boolean fluent() default false; }"),
        ("e/FluentRefs.java", FLUENT_REFS),
    ];
    assert_eq!(lines("CheckReturnValue", &files, &["--checkreturnvalue-packages", "e", "--lombok"]), vec![50, 51, 52, 53, 54]);
}

const MOCKED_STATIC_API: &str = "package org.mockito;

import org.mockito.stubbing.OngoingStubbing;
import org.mockito.verification.VerificationMode;

public interface MockedStatic<T> extends AutoCloseable {
  @FunctionalInterface
  interface Verification {
    void apply() throws Throwable;
  }
  <S> OngoingStubbing<S> when(Verification verification);
  void verify(Verification verification);
  void verify(Verification verification, VerificationMode mode);
  @Override void close();
}
";

const MOCKED_STATIC_MOCKITO: &str = "package org.mockito;

import org.mockito.verification.VerificationMode;

public class Mockito {
  public static <T> MockedStatic<T> mockStatic(Class<T> type) { return null; }
  public static VerificationMode times(int count) { return null; }
}
";

const MOCKED_STATIC_TEST: &str = "package e;

import static org.mockito.Mockito.mockStatic;
import static org.mockito.Mockito.times;
import java.util.List;
import org.mockito.MockedStatic;

class MockedStaticTest {
  static class Texts {
    static List<String> split(String input) { return List.of(input); }
    static String defaultTag() { return \"a\"; }
  }

  void skipped(String input) {
    try (MockedStatic<Texts> mocked = mockStatic(Texts.class)) {
      mocked.when(() -> Texts.split(input)).thenReturn(List.of(\"a\"));
      mocked.when(() -> { Texts.split(input); }).thenReturn(List.of(\"a\"));
      mocked.verify(() -> Texts.split(input));
      mocked.verify(() -> Texts.split(input), times(1));
      mocked.when(Texts::defaultTag).thenReturn(\"x\");
      mocked.verify(Texts::defaultTag, times(1));
    }
  }

  void reported(String input) {
    try (MockedStatic<Texts> mocked = mockStatic(Texts.class)) {
      Texts.split(input);
      mocked.when(() -> {
        Texts.split(input);
        Texts.defaultTag();
      }).thenReturn(List.of(\"a\"));
      Runnable r = () -> Texts.split(input);
      r.run();
    }
  }
}
";

#[test]
fn check_return_value_skips_mocked_static_when_and_verify() {
    let files = [
        ("org/mockito/MockedStatic.java", MOCKED_STATIC_API),
        ("org/mockito/Mockito.java", MOCKED_STATIC_MOCKITO),
        ("org/mockito/stubbing/OngoingStubbing.java", MOCKITO_ONGOING),
        ("org/mockito/verification/VerificationMode.java", "package org.mockito.verification; public interface VerificationMode {}"),
        ("e/MockedStaticTest.java", MOCKED_STATIC_TEST),
    ];
    assert_eq!(lines("CheckReturnValue", &files, &["--checkreturnvalue-packages", "e"]), vec![27, 29, 30, 32]);
}

const ANSWER_MOCKITO: &str = "package org.mockito;

import org.mockito.stubbing.Answer;
import org.mockito.stubbing.OngoingStubbing;
import org.mockito.stubbing.Stubber;

public class Mockito {
  public static <T> T mock(Class<T> type) { return null; }
  public static Stubber doAnswer(Answer<?> answer) { return null; }
  public static <T> OngoingStubbing<T> when(T call) { return null; }
}
";

const ANSWER_BDD: &str = "package org.mockito;

import org.mockito.stubbing.Answer;

public class BDDMockito {
  public interface BDDMyOngoingStubbing<T> {
    BDDMyOngoingStubbing<T> willAnswer(Answer<?> answer);
    BDDMyOngoingStubbing<T> will(Answer<?> answer);
  }
  public interface BDDStubber {
    <T> T given(T mock);
  }
  public static <T> BDDMyOngoingStubbing<T> given(T call) { return null; }
  public static BDDStubber willAnswer(Answer<?> answer) { return null; }
}
";

const ANSWER_ONGOING: &str = "package org.mockito.stubbing;

public interface OngoingStubbing<T> {
  OngoingStubbing<T> thenReturn(T value);
  OngoingStubbing<T> thenAnswer(Answer<?> answer);
  OngoingStubbing<T> then(Answer<?> answer);
}
";

const ANSWER_TEST: &str = "package e;

import static org.mockito.BDDMockito.given;
import static org.mockito.BDDMockito.willAnswer;
import static org.mockito.Mockito.doAnswer;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.when;
import java.util.List;
import org.mockito.invocation.InvocationOnMock;
import org.mockito.stubbing.Answer;

class AnswerTest {
  static class Pump { int run(String job) { return 1; } }
  static class Job { int start() { return 0; } }
  static class Loader {
    int loadMany(List<String> keys) { return 0; }
    int loadSingle(String key) { return 1; }
  }
  static class BaseAnswer implements Answer<Integer> {
    BaseAnswer(int seed) {}
    @Override public Integer answer(InvocationOnMock inv) { return 0; }
  }
  static Answer<Integer> wrap(int value) { return inv -> value; }

  void skipped(List<String> keys) {
    Pump pump = mock(Pump.class);
    Job job = mock(Job.class);
    Loader loader = mock(Loader.class);
    when(job.start()).thenAnswer(inv -> pump.run(\"a\"));
    when(loader.loadMany(keys)).thenAnswer(inv -> {
      int n = 0;
      for (String k : keys) n += loader.loadSingle(k);
      return n;
    });
    when(job.start()).then(inv -> pump.run(\"b\"));
    doAnswer(inv -> pump.run(\"c\")).when(job).start();
    given(job.start()).willAnswer(inv -> pump.run(\"d\"));
    willAnswer(inv -> pump.run(\"e\")).given(job).start();
    when(job.start()).thenAnswer(new Answer<Integer>() {
      @Override public Integer answer(InvocationOnMock inv) {
        return pump.run(\"f\");
      }
    });
  }

  void reported() {
    Pump pump = mock(Pump.class);
    Job job = mock(Job.class);
    pump.run(\"direct\");
    when(job.start()).thenAnswer(wrap(pump.run(\"arg\")));
    when(job.start()).thenAnswer(new BaseAnswer(pump.run(\"ctor\")) {
      @Override public Integer answer(InvocationOnMock inv) {
        return pump.run(\"body\");
      }
    });
  }
}
";

#[test]
fn direct_invocation_on_mock_skips_calls_inside_answer_callbacks() {
    let files = [
        ("org/mockito/Mockito.java", ANSWER_MOCKITO),
        ("org/mockito/BDDMockito.java", ANSWER_BDD),
        ("org/mockito/invocation/InvocationOnMock.java", "package org.mockito.invocation; public interface InvocationOnMock {}"),
        ("org/mockito/stubbing/Answer.java", "package org.mockito.stubbing; @FunctionalInterface public interface Answer<T> { T answer(org.mockito.invocation.InvocationOnMock invocation); }"),
        ("org/mockito/stubbing/Stubber.java", MOCKITO_STUBBER),
        ("org/mockito/stubbing/OngoingStubbing.java", ANSWER_ONGOING),
        ("e/AnswerTest.java", ANSWER_TEST),
    ];
    assert_eq!(lines("DirectInvocationOnMock", &files, &[]), vec![49, 50, 51]);
}

const THROW_ASSERTION_ASSERTJ: &str = "package org.assertj.core.api;

public class Assertions {
  public static ThrowableAssert assertThatThrownBy(ThrowableAssert.ThrowingCallable callable) { return null; }
  public static ThrowableAssert assertThatCode(ThrowableAssert.ThrowingCallable callable) { return null; }
}
";

const THROW_ASSERTION_ASSERTJ_TYPE: &str = "package org.assertj.core.api;

public class ThrowableAssert {
  @FunctionalInterface
  public interface ThrowingCallable {
    void call() throws Throwable;
  }
  public ThrowableAssert hasMessageContaining(String value) { return this; }
  public void doesNotThrowAnyException() {}
}
";

const THROW_ASSERTION_JUNIT: &str = "package org.junit.jupiter.api;

import org.junit.jupiter.api.function.Executable;

public class Assertions {
  public static <T extends Throwable> T assertThrows(Class<T> type, Executable executable) { return null; }
  public static void assertDoesNotThrow(Executable executable) {}
}
";

const THROW_ASSERTION_TEST: &str = "package e;

import static org.assertj.core.api.Assertions.assertThatCode;
import static org.assertj.core.api.Assertions.assertThatThrownBy;
import static org.junit.jupiter.api.Assertions.assertDoesNotThrow;
import static org.junit.jupiter.api.Assertions.assertThrows;
import java.util.Iterator;
import java.util.List;
import java.util.function.Function;
import org.junit.jupiter.api.function.Executable;

class ThrowAssertionTest {
  interface Reader { Iterator<String> iterate(); }
  interface Store { <T> T readWith(Function<Reader, T> fn); }
  void noop() {}

  void skipped(Store store, List<String> list) {
    assertThatThrownBy(() -> store.readWith(r -> {
      var it = r.iterate();
      it.hasNext();
      return null;
    })).hasMessageContaining(\"required\");
    assertThrows(IllegalStateException.class, () -> {
      list.size();
      noop();
    });
    assertThatCode(() -> store.readWith(r -> {
      r.iterate().hasNext();
      return null;
    })).hasMessageContaining(\"required\");
    assertThrows(IllegalStateException.class, new Executable() {
      @Override public void execute() {
        list.size();
        noop();
      }
    });
  }

  void reported(Store store, List<String> list) {
    store.readWith(r -> {
      var it = r.iterate();
      it.hasNext();
      return null;
    });
    list.size();
    assertDoesNotThrow(() -> {
      list.size();
      noop();
    });
    assertThatCode(() -> {
      list.size();
      noop();
    }).doesNotThrowAnyException();
  }
}
";

#[test]
fn return_value_ignored_skips_calls_in_throw_assertion_lambdas() {
    let files = [
        ("org/assertj/core/api/Assertions.java", THROW_ASSERTION_ASSERTJ),
        ("org/assertj/core/api/ThrowableAssert.java", THROW_ASSERTION_ASSERTJ_TYPE),
        ("org/junit/jupiter/api/Assertions.java", THROW_ASSERTION_JUNIT),
        ("org/junit/jupiter/api/function/Executable.java", "package org.junit.jupiter.api.function; @FunctionalInterface public interface Executable { void execute() throws Throwable; }"),
        ("e/ThrowAssertionTest.java", THROW_ASSERTION_TEST),
    ];
    assert_eq!(lines("ReturnValueIgnored", &files, &[]), vec![42, 45, 47, 51]);
}
